//! Changed files with the symbols each change touches.

use std::fs;
use std::path::Path;

use super::diff::{FileDiff, FileStatus, Hunk, parse_diff};
use super::run::Git;
use super::symbols::{ChangedSymbol, changed_symbols};
use crate::error::Result;
use crate::lang::Lang;
use crate::parse::{Def, parse_source, read_source};
use crate::workspace::Workspace;

/// Larger files are listed without reading or parsing them.
pub const MAX_PARSE_BYTES: u64 = 1024 * 1024;

/// Flags for every diff: hunk headers only, renames, fixed prefixes, root-relative paths.
pub const DIFF_FLAGS: [&str; 8] = [
    "--unified=0",
    "--no-color",
    "--no-ext-diff",
    "--no-textconv",
    "--find-renames",
    "--relative",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

/// One changed file and the definitions its hunks touch.
#[derive(Clone, Debug)]
pub struct FileChange {
    pub diff: FileDiff,
    pub symbols: Vec<ChangedSymbol>,
}

/// The changed files of a working tree or commit.
#[derive(Clone, Debug, Default)]
pub struct ChangeSet {
    /// The first `limit` changed files, in git's path order (untracked files last).
    pub files: Vec<FileChange>,
    /// Number of changed files, including those beyond the limit.
    pub total_files: usize,
}

/// True if symbols can be extracted from `rel`.
pub fn supported(rel: &str) -> bool {
    Lang::from_path(Path::new(rel)).is_some()
}

/// Builds a `FileChange` from a diff and the file contents before and after it.
pub fn file_change(diff: FileDiff, before: Option<&str>, after: Option<&str>) -> FileChange {
    let old = defs_of(diff.before_path(), before);
    let new = defs_of(&diff.path, after);
    let expects_old = !matches!(diff.status, FileStatus::Added | FileStatus::Untracked);
    let expects_new = diff.status != FileStatus::Deleted;
    let complete = (!expects_old || old.is_some()) && (!expects_new || new.is_some());
    let symbols = if diff.binary || !complete {
        Vec::new()
    } else {
        changed_symbols(&diff, old.as_deref(), new.as_deref())
    };
    FileChange { diff, symbols }
}

/// Staged, unstaged and untracked changes under `scope` (`""` = whole workspace).
pub fn worktree_changes(
    git: &Git,
    workspace: &Workspace,
    scope: &str,
    limit: usize,
) -> Result<ChangeSet> {
    let head = git.head()?;
    let mut pending: Vec<Pending> = match &head {
        Some(head) => {
            let mut args = vec!["diff"];
            args.extend(DIFF_FLAGS);
            args.push(head);
            push_scope(&mut args, scope);
            parse_diff(&git.run(&args)?)
                .into_iter()
                .map(Pending::Tracked)
                .collect()
        }
        None => list_files(git, &["--cached"], scope)?
            .into_iter()
            .map(|rel| Pending::New(rel, FileStatus::Added))
            .collect(),
    };
    pending.extend(
        list_files(git, &["--others", "--exclude-standard"], scope)?
            .into_iter()
            .map(|rel| Pending::New(rel, FileStatus::Untracked)),
    );

    let total_files = pending.len();
    let mut files = Vec::new();
    for item in pending.into_iter().take(limit) {
        files.push(match item {
            Pending::Tracked(diff) => tracked_change(git, workspace, head.as_deref(), diff)?,
            Pending::New(rel, status) => new_file_change(workspace, rel, status),
        });
    }
    Ok(ChangeSet { files, total_files })
}

enum Pending {
    Tracked(FileDiff),
    New(String, FileStatus),
}

fn tracked_change(
    git: &Git,
    workspace: &Workspace,
    head: Option<&str>,
    diff: FileDiff,
) -> Result<FileChange> {
    let wanted = !diff.binary && (supported(&diff.path) || supported(diff.before_path()));
    let before = match head {
        Some(head) if wanted && diff.status != FileStatus::Added => {
            git.show_file(head, diff.before_path())?
        }
        _ => None,
    };
    let after = if wanted && diff.status != FileStatus::Deleted {
        read_worktree(workspace, &diff.path)
    } else {
        None
    };
    Ok(file_change(diff, before.as_deref(), after.as_deref()))
}

/// A file git has no previous version of: every line is an addition.
fn new_file_change(workspace: &Workspace, rel: String, status: FileStatus) -> FileChange {
    let text = read_worktree(workspace, &rel);
    let lines = text.as_deref().map_or(0, |t| t.lines().count());
    let hunks = if lines > 0 {
        vec![Hunk {
            old_start: 0,
            old_lines: 0,
            new_start: 1,
            new_lines: lines,
        }]
    } else {
        Vec::new()
    };
    let diff = FileDiff {
        path: rel,
        old_path: None,
        status,
        binary: text.is_none(),
        hunks,
    };
    file_change(diff, None, text.as_deref())
}

/// Parses `source` as the language of `rel`; `None` if unsupported, absent or too large.
fn defs_of(rel: &str, source: Option<&str>) -> Option<Vec<Def>> {
    let source = source?;
    let lang = Lang::from_path(Path::new(rel))?;
    if source.len() as u64 > MAX_PARSE_BYTES {
        return None;
    }
    parse_source(lang, source).ok().map(|parsed| parsed.defs)
}

/// A working-tree file as text; `None` if missing, outside the root, too large or binary.
fn read_worktree(workspace: &Workspace, rel: &str) -> Option<String> {
    let path = workspace.resolve(rel).ok()?;
    let metadata = fs::metadata(&path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_PARSE_BYTES {
        return None;
    }
    let text = read_source(&path).ok()?;
    (!text.contains('\0')).then_some(text)
}

fn list_files(git: &Git, flags: &[&str], scope: &str) -> Result<Vec<String>> {
    let mut args = vec!["ls-files", "-z"];
    args.extend_from_slice(flags);
    push_scope(&mut args, scope);
    Ok(git
        .run(&args)?
        .split('\0')
        .filter(|rel| !rel.is_empty())
        .map(str::to_string)
        .collect())
}

/// Appends `-- scope` (or just `--` for the whole workspace).
pub fn push_scope<'a>(args: &mut Vec<&'a str>, scope: &'a str) {
    args.push("--");
    if !scope.is_empty() {
        args.push(scope);
    }
}
