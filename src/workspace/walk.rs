//! Source file discovery honoring .gitignore and .repomindignore.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ignore::{DirEntry, WalkBuilder};

use super::paths::Workspace;
use crate::lang::Lang;
use crate::log_warn;

/// Extra ignore file (gitignore syntax) read in every directory.
pub const IGNORE_FILE: &str = ".repomindignore";

/// Directories that are never indexed, even when not ignored.
pub const SKIP_DIRS: &[&str] = &[
    "node_modules",
    "target",
    "venv",
    "__pycache__",
    "bower_components",
];

/// Limits for one walk.
#[derive(Clone, Copy, Debug)]
pub struct WalkOptions {
    pub max_files: usize,
    pub max_file_bytes: u64,
}

impl Default for WalkOptions {
    fn default() -> Self {
        WalkOptions {
            max_files: 20_000,
            max_file_bytes: 1024 * 1024,
        }
    }
}

/// One indexable file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    /// Root-relative path with `/` separators.
    pub rel: String,
    pub abs: PathBuf,
    pub lang: Lang,
    pub size: u64,
    pub mtime: Option<SystemTime>,
}

/// Walk output, sorted by `rel`.
#[derive(Debug, Default)]
pub struct WalkResult {
    pub files: Vec<SourceFile>,
    /// More than `max_files` source files exist.
    pub truncated: bool,
    /// Source files skipped because they exceed `max_file_bytes`.
    pub skipped_large: usize,
}

/// Lists indexable source files under the workspace root.
pub fn walk(workspace: &Workspace, options: &WalkOptions) -> WalkResult {
    let mut result = WalkResult::default();
    for entry in entries(workspace) {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                log_warn!("skipping unreadable entry: {error}");
                continue;
            }
        };
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        let path = entry.path();
        let Some(lang) = Lang::from_path(path) else {
            continue;
        };
        let Some(rel) = workspace.relative(path) else {
            continue;
        };
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                log_warn!("skipping {rel}: {error}");
                continue;
            }
        };
        if metadata.len() > options.max_file_bytes {
            result.skipped_large += 1;
            continue;
        }
        if result.files.len() >= options.max_files {
            result.truncated = true;
            break;
        }
        result.files.push(SourceFile {
            rel,
            abs: path.to_path_buf(),
            lang,
            size: metadata.len(),
            mtime: metadata.modified().ok(),
        });
    }
    result.files.sort_by(|a, b| a.rel.cmp(&b.rel));
    result
}

/// Shared discovery rules for source indexing and repository text search.
pub fn entries(workspace: &Workspace) -> ignore::Walk {
    WalkBuilder::new(workspace.root())
        .hidden(true)
        .parents(true)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .require_git(false)
        .follow_links(false)
        .add_custom_ignore_filename(IGNORE_FILE)
        .sort_by_file_name(|a, b| a.cmp(b))
        .filter_entry(|entry| {
            !is_skipped_dir(entry)
                && !(entry.file_type().is_some_and(|kind| kind.is_file())
                    && is_minified(entry.path()))
        })
        .build()
}

fn is_skipped_dir(entry: &DirEntry) -> bool {
    entry.depth() > 0
        && entry.file_type().is_some_and(|kind| kind.is_dir())
        && entry
            .file_name()
            .to_str()
            .is_some_and(|name| SKIP_DIRS.contains(&name))
}

fn is_minified(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(".min.js"))
}
