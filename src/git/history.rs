//! Recent commits and the symbols each one touched.

use super::changes::{ChangeSet, DIFF_FLAGS, file_change, push_scope, supported};
use super::diff::{FileStatus, parse_diff};
use super::run::Git;
use crate::error::Result;

/// Separates the fields of one commit in the log output.
const FIELD: char = '\u{1f}';
/// Ends one commit record.
const RECORD: char = '\u{1e}';
const LOG_FORMAT: &str = "--format=%H%x1f%h%x1f%ad%x1f%an%x1f%P%x1f%s%x1e";

/// One commit from `git log`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    pub id: String,
    pub short_id: String,
    /// Author date as `YYYY-MM-DD`.
    pub date: String,
    pub author: String,
    pub subject: String,
    pub parents: Vec<String>,
}

impl Commit {
    pub fn is_merge(&self) -> bool {
        self.parents.len() > 1
    }
}

/// The newest `count` commits on HEAD touching `scope` (`""` = the workspace root).
pub fn recent_commits(git: &Git, count: usize, scope: &str) -> Result<Vec<Commit>> {
    if git.head()?.is_none() {
        return Ok(Vec::new());
    }
    let max = format!("--max-count={count}");
    let mut args = vec![
        "log",
        max.as_str(),
        "--no-show-signature",
        "--date=short",
        LOG_FORMAT,
    ];
    push_scope(&mut args, if scope.is_empty() { "." } else { scope });
    Ok(parse_log(&git.run(&args)?))
}

fn parse_log(text: &str) -> Vec<Commit> {
    text.split(RECORD)
        .filter_map(|record| {
            let mut fields = record.trim_start_matches(['\r', '\n']).split(FIELD);
            let id = fields.next()?.to_string();
            if id.is_empty() {
                return None;
            }
            Some(Commit {
                id,
                short_id: fields.next()?.to_string(),
                date: fields.next()?.to_string(),
                author: fields.next()?.to_string(),
                parents: fields
                    .next()?
                    .split_whitespace()
                    .map(str::to_string)
                    .collect(),
                subject: fields.next()?.to_string(),
            })
        })
        .collect()
}

/// Files changed by `commit` against its first parent (a root commit adds everything).
pub fn commit_changes(git: &Git, commit: &Commit, scope: &str, limit: usize) -> Result<ChangeSet> {
    let parent = commit.parents.first().map(String::as_str);
    let mut args = vec!["diff-tree", "-r", "--no-commit-id", "-p"];
    args.extend(DIFF_FLAGS);
    match parent {
        Some(parent) => args.push(parent),
        None => args.push("--root"),
    }
    args.push(&commit.id);
    push_scope(&mut args, scope);

    let diffs = parse_diff(&git.run(&args)?);
    let total_files = diffs.len();
    let mut files = Vec::new();
    for diff in diffs.into_iter().take(limit) {
        let wanted = !diff.binary && (supported(&diff.path) || supported(diff.before_path()));
        let before = match parent {
            Some(parent) if wanted && diff.status != FileStatus::Added => {
                git.show_file(parent, diff.before_path())?
            }
            _ => None,
        };
        let after = if wanted && diff.status != FileStatus::Deleted {
            git.show_file(&commit.id, &diff.path)?
        } else {
            None
        };
        files.push(file_change(diff, before.as_deref(), after.as_deref()));
    }
    Ok(ChangeSet { files, total_files })
}
