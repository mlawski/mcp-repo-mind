//! Builds and incrementally refreshes the index, parsing files in parallel.

use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

use super::model::{FileIndex, Index};
use crate::parse::parse_file;
use crate::workspace::{SourceFile, WalkOptions, Workspace, walk};
use crate::{log_info, log_warn};

/// Upper bound on parser threads.
pub const MAX_THREADS: usize = 8;

/// Walks the workspace and parses every source file.
pub fn build(workspace: &Workspace, options: &WalkOptions) -> Index {
    let started = Instant::now();
    let walked = walk(workspace, options);
    let files = index_files(&walked.files, None);
    log_info!(
        "indexed {} file(s) in {} ms",
        files.len(),
        started.elapsed().as_millis()
    );
    Index::new(files, walked.truncated, walked.skipped_large, 1)
}

/// Re-walks the workspace and re-parses only changed files.
/// Returns `None` when the snapshot would be identical to `previous`.
pub fn refresh(workspace: &Workspace, options: &WalkOptions, previous: &Index) -> Option<Index> {
    let started = Instant::now();
    let walked = walk(workspace, options);
    let files = index_files(&walked.files, Some(previous));
    let unchanged = walked.truncated == previous.truncated
        && walked.skipped_large == previous.skipped_large
        && files.len() == previous.files.len()
        && files
            .iter()
            .zip(&previous.files)
            .all(|(new, old)| Arc::ptr_eq(new, old));
    if unchanged {
        return None;
    }
    log_info!(
        "refreshed index ({} file(s)) in {} ms",
        files.len(),
        started.elapsed().as_millis()
    );
    Some(Index::new(
        files,
        walked.truncated,
        walked.skipped_large,
        previous.generation + 1,
    ))
}

/// Reuses fresh entries from `previous` and parses the rest; keeps walk order.
fn index_files(files: &[SourceFile], previous: Option<&Index>) -> Vec<Arc<FileIndex>> {
    let mut slots: Vec<Option<Arc<FileIndex>>> = files
        .iter()
        .map(|file| {
            previous
                .and_then(|index| index.file(&file.rel))
                .filter(|old| old.is_fresh(file))
                .map(Arc::clone)
        })
        .collect();
    let todo: Vec<usize> = (0..files.len()).filter(|&i| slots[i].is_none()).collect();
    for (i, entry) in parse_parallel(files, &todo) {
        slots[i] = Some(entry);
    }
    slots.into_iter().flatten().collect()
}

/// Parses `files[i]` for every `i` in `todo`; results come back in any order.
fn parse_parallel(files: &[SourceFile], todo: &[usize]) -> Vec<(usize, Arc<FileIndex>)> {
    let workers = thread::available_parallelism()
        .map_or(1, NonZeroUsize::get)
        .min(MAX_THREADS)
        .min(todo.len() / 2);
    if workers <= 1 {
        return todo
            .iter()
            .filter_map(|&i| parse_one(&files[i]).map(|entry| (i, entry)))
            .collect();
    }
    let next = &AtomicUsize::new(0);
    thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(move || {
                    let mut done = Vec::new();
                    while let Some(&i) = todo.get(next.fetch_add(1, Ordering::Relaxed)) {
                        if let Some(entry) = parse_one(&files[i]) {
                            done.push((i, entry));
                        }
                    }
                    done
                })
            })
            .collect();
        let mut results = Vec::with_capacity(todo.len());
        for handle in handles {
            match handle.join() {
                Ok(done) => results.extend(done),
                Err(_) => log_warn!("a parser thread panicked; some files were not indexed"),
            }
        }
        results
    })
}

fn parse_one(file: &SourceFile) -> Option<Arc<FileIndex>> {
    match parse_file(file.lang, &file.abs) {
        Ok(parsed) => Some(Arc::new(FileIndex::new(file, parsed))),
        Err(error) => {
            log_warn!("not indexing {}: {error}", file.rel);
            None
        }
    }
}
