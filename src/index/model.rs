//! Immutable in-memory index: definitions and reference counts per file.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::SystemTime;

use crate::lang::Lang;
use crate::parse::{Def, ParsedFile};
use crate::workspace::SourceFile;

/// How often one identifier is referenced in one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefCount {
    pub name: String,
    pub count: u32,
}

/// Index data for one file; shared through `Arc` so refreshes can reuse it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileIndex {
    /// Root-relative path with `/` separators.
    pub rel: String,
    pub lang: Lang,
    pub size: u64,
    pub mtime: Option<SystemTime>,
    pub line_count: usize,
    pub has_errors: bool,
    /// Definitions sorted by start offset (see `ParsedFile::defs`).
    pub defs: Vec<Def>,
    /// Referenced identifiers, sorted by name.
    pub refs: Vec<RefCount>,
}

impl FileIndex {
    pub fn new(file: &SourceFile, parsed: ParsedFile) -> FileIndex {
        let mut counts: HashMap<String, u32> = HashMap::new();
        for reference in parsed.refs {
            *counts.entry(reference.name).or_insert(0) += 1;
        }
        let mut refs: Vec<RefCount> = counts
            .into_iter()
            .map(|(name, count)| RefCount { name, count })
            .collect();
        refs.sort_by(|a, b| a.name.cmp(&b.name));
        FileIndex {
            rel: file.rel.clone(),
            lang: file.lang,
            size: file.size,
            mtime: file.mtime,
            line_count: parsed.line_count,
            has_errors: parsed.has_errors,
            defs: parsed.defs,
            refs,
        }
    }

    /// True when `file` still has the language, size and mtime this entry was built from.
    pub fn is_fresh(&self, file: &SourceFile) -> bool {
        self.lang == file.lang
            && self.size == file.size
            && self.mtime.is_some()
            && self.mtime == file.mtime
    }

    /// Number of lines on which `name` is referenced in this file.
    pub fn ref_count(&self, name: &str) -> u32 {
        self.refs
            .binary_search_by(|r| r.name.as_str().cmp(name))
            .map_or(0, |i| self.refs[i].count)
    }
}

/// Address of one definition inside an `Index`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DefId {
    pub file: usize,
    pub def: usize,
}

/// One consistent snapshot of the workspace.
#[derive(Debug, Default)]
pub struct Index {
    /// All indexed files, sorted by `rel`.
    pub files: Vec<Arc<FileIndex>>,
    /// The walk stopped at its file limit.
    pub truncated: bool,
    /// Source files skipped because they are too large.
    pub skipped_large: usize,
    /// Increases whenever a refresh produces a different snapshot.
    pub generation: u64,
    by_rel: HashMap<String, usize>,
    by_name: HashMap<String, Vec<DefId>>,
}

impl Index {
    pub fn new(
        mut files: Vec<Arc<FileIndex>>,
        truncated: bool,
        skipped_large: usize,
        generation: u64,
    ) -> Index {
        files.sort_by(|a, b| a.rel.cmp(&b.rel));
        let mut by_rel = HashMap::with_capacity(files.len());
        let mut by_name: HashMap<String, Vec<DefId>> = HashMap::new();
        for (file_index, file) in files.iter().enumerate() {
            by_rel.insert(file.rel.clone(), file_index);
            for (def_index, def) in file.defs.iter().enumerate() {
                by_name.entry(def.name.clone()).or_default().push(DefId {
                    file: file_index,
                    def: def_index,
                });
            }
        }
        Index {
            files,
            truncated,
            skipped_large,
            generation,
            by_rel,
            by_name,
        }
    }

    /// Position of `rel` in `files`.
    pub fn file_index(&self, rel: &str) -> Option<usize> {
        self.by_rel.get(rel).copied()
    }

    pub fn file(&self, rel: &str) -> Option<&Arc<FileIndex>> {
        self.file_index(rel).map(|i| &self.files[i])
    }

    /// The definition behind `id` (panics on an id from another snapshot).
    pub fn def(&self, id: DefId) -> &Def {
        &self.files[id.file].defs[id.def]
    }

    /// Every definition (including `impl` blocks) whose simple name is `name`,
    /// ordered by file then position.
    pub fn defs_named(&self, name: &str) -> &[DefId] {
        self.by_name.get(name).map_or(&[], Vec::as_slice)
    }

    /// All distinct definition names with their definitions (arbitrary order).
    pub fn names(&self) -> impl Iterator<Item = (&str, &[DefId])> {
        self.by_name
            .iter()
            .map(|(name, ids)| (name.as_str(), ids.as_slice()))
    }

    /// Total number of definitions in all files.
    pub fn symbol_count(&self) -> usize {
        self.files.iter().map(|file| file.defs.len()).sum()
    }
}

/// True when `rel` is `scope` itself or lies inside the `scope` directory.
/// An empty scope matches everything.
pub fn in_scope(rel: &str, scope: &str) -> bool {
    scope.is_empty()
        || rel == scope
        || rel
            .strip_prefix(scope)
            .is_some_and(|rest| rest.starts_with('/'))
}
