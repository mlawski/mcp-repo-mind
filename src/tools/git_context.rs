//! `get_git_context`: uncommitted changes or recent commits, mapped to symbols,
//! followed by the stored learnings about the changed code.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use super::args::{clamp_or, parse_args};
use super::registry::{Behavior, Tool, ToolError, ToolSpec};
use crate::context::AppContext;
use crate::git::{ChangeSet, FileChange, Git, commit_changes, recent_commits, worktree_changes};
use crate::log_warn;
use crate::memory::{Learning, Touched, related_to};
use crate::render::line_label;

pub const DEFAULT_COMMITS: usize = 3;
pub const MAX_COMMITS: usize = 20;
/// Files detailed per change set (the uncommitted changes, or one commit).
pub const MAX_FILES: usize = 30;
/// Symbols listed per file.
pub const MAX_SYMBOLS: usize = 20;
/// Related learnings listed after the changes.
pub const MAX_LEARNINGS: usize = 10;

/// Heading of the related-learnings section.
pub const LEARNINGS_HEADING: &str = "Learnings about the changed code (check that they still \
     hold; update or delete stale ones with manage_learnings):";

pub struct GitContextTool {
    ctx: Arc<AppContext>,
}

impl GitContextTool {
    pub fn new(ctx: Arc<AppContext>) -> Self {
        GitContextTool { ctx }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Uncommitted,
    Recent,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    mode: Option<Mode>,
    commits: Option<usize>,
    path: Option<String>,
}

impl Tool for GitContextTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "get_git_context",
            title: "Git context",
            description: "What changed, mapped to code symbols: uncommitted work (staged, unstaged and \
                          untracked files vs HEAD) or the last N commits. Each file shows its status \
                          (A/M/D/R/?), +/- line counts and the functions, classes and methods that \
                          were added, modified or removed. Stored learnings about the changed files \
                          or symbols are listed at the end, so stale ones can be fixed. Use it to \
                          resume work or review a change without reading raw diffs.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "mode": {
                        "type": "string",
                        "enum": ["uncommitted", "recent"],
                        "description": "uncommitted (default) or recent commits; recent is implied when commits is given"
                    },
                    "commits": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": MAX_COMMITS,
                        "default": DEFAULT_COMMITS,
                        "description": "How many recent commits to show (mode=recent)"
                    },
                    "path": { "type": "string", "description": "Only changes under this file or directory" }
                },
                "additionalProperties": false
            }),
            behavior: Behavior::ReadOnly,
        }
    }

    fn call(&self, args: Value) -> Result<String, ToolError> {
        let args: Args = parse_args(args)?;
        let scope = match args.path.as_deref() {
            Some(path) => self.ctx.workspace.normalize(path)?,
            None => String::new(),
        };
        let git = Git::new(self.ctx.workspace.root());
        if !git.is_repo()? {
            return Err(ToolError::Failed(
                "the workspace is not inside a git repository".to_string(),
            ));
        }
        let mode = match (args.mode, args.commits) {
            (Some(mode), _) => mode,
            (None, Some(_)) => Mode::Recent,
            (None, None) => Mode::Uncommitted,
        };
        let mut touched = Vec::new();
        let mut out = match mode {
            Mode::Uncommitted => self.uncommitted(&git, &scope, &mut touched)?,
            Mode::Recent => {
                let count = clamp_or(args.commits, DEFAULT_COMMITS, 1, MAX_COMMITS);
                recent(&git, &scope, count, &mut touched)?
            }
        };
        self.append_learnings(&mut out, &touched);
        Ok(out)
    }
}

impl GitContextTool {
    fn uncommitted(
        &self,
        git: &Git,
        scope: &str,
        touched: &mut Vec<Touched>,
    ) -> Result<String, ToolError> {
        let set = worktree_changes(git, &self.ctx.workspace, scope, MAX_FILES)?;
        let place = under(scope);
        if set.total_files == 0 {
            return Ok(format!("No uncommitted changes{place}.\n"));
        }
        let base = if git.head()?.is_some() {
            "vs HEAD"
        } else {
            "(no commits yet)"
        };
        let mut out = format!(
            "Uncommitted changes{place} {base}: {}\n",
            counted(set.total_files, "file")
        );
        render_files(&mut out, &set, "", touched);
        Ok(out)
    }

    /// Lists the learnings anchored to `touched`; nothing when none are.
    fn append_learnings(&self, out: &mut String, touched: &[Touched]) {
        if touched.is_empty() {
            return;
        }
        let learnings = match self.ctx.learnings.anchored() {
            Ok(learnings) => related_to(learnings, touched),
            Err(error) => {
                log_warn!("could not check learnings against the changes: {error}");
                return;
            }
        };
        if learnings.is_empty() {
            return;
        }
        out.push_str(&format!("\n{LEARNINGS_HEADING}\n"));
        for learning in learnings.iter().take(MAX_LEARNINGS) {
            out.push_str(&format!(
                "  #{} [{}] {}{}\n",
                learning.id,
                learning.kind.as_str(),
                learning.title,
                anchor(learning)
            ));
        }
        if learnings.len() > MAX_LEARNINGS {
            out.push_str(&format!(
                "  ... {} more (manage_learnings action=query with module or symbol)\n",
                learnings.len() - MAX_LEARNINGS
            ));
        }
    }
}

fn recent(
    git: &Git,
    scope: &str,
    count: usize,
    touched: &mut Vec<Touched>,
) -> Result<String, ToolError> {
    let commits = recent_commits(git, count, scope)?;
    if commits.is_empty() {
        let text = if git.head()?.is_none() {
            "No commits yet.\n".to_string()
        } else if scope.is_empty() {
            "No commits touch the workspace.\n".to_string()
        } else {
            format!("No commits touch '{scope}'.\n")
        };
        return Ok(text);
    }
    let mut out = format!(
        "Last {}{}:\n",
        counted(commits.len(), "commit"),
        under(scope)
    );
    for commit in &commits {
        let merge = if commit.is_merge() { " (merge)" } else { "" };
        out.push_str(&format!(
            "{} {} {}: {}{merge}\n",
            commit.short_id, commit.date, commit.author, commit.subject
        ));
        let set = commit_changes(git, commit, scope, MAX_FILES)?;
        if set.total_files == 0 {
            out.push_str("  (no file changes)\n");
        }
        render_files(&mut out, &set, "  ", touched);
    }
    Ok(out)
}

/// Renders the detailed files of `set` and records each in `touched`.
fn render_files(out: &mut String, set: &ChangeSet, indent: &str, touched: &mut Vec<Touched>) {
    for change in &set.files {
        out.push_str(&format!("{indent}{}\n", file_line(change)));
        for symbol in change.symbols.iter().take(MAX_SYMBOLS) {
            let lines = symbol
                .span
                .map(|span| format!(" {}", line_label(&span)))
                .unwrap_or_default();
            out.push_str(&format!(
                "{indent}  {} {} {}{lines}\n",
                symbol.change.name(),
                symbol.kind.name(),
                symbol.qualified
            ));
        }
        if change.symbols.len() > MAX_SYMBOLS {
            out.push_str(&format!(
                "{indent}  ... {} more symbols\n",
                change.symbols.len() - MAX_SYMBOLS
            ));
        }
        touched.push(Touched {
            path: change.diff.path.clone(),
            symbols: change
                .symbols
                .iter()
                .map(|symbol| symbol.qualified.clone())
                .collect(),
            moved: false,
        });
        if let Some(old) = &change.diff.old_path {
            touched.push(Touched {
                path: old.clone(),
                symbols: Vec::new(),
                moved: true,
            });
        }
    }
    if set.total_files > set.files.len() {
        out.push_str(&format!(
            "{indent}... {} more files (narrow with path)\n",
            set.total_files - set.files.len()
        ));
    }
}

/// `M src/lib.rs +3 -1`, `R old.py -> new.py +0 -0` or `A logo.png (binary)`.
fn file_line(change: &FileChange) -> String {
    let diff = &change.diff;
    let path = match &diff.old_path {
        Some(old) => format!("{old} -> {}", diff.path),
        None => diff.path.clone(),
    };
    let counts = if diff.binary {
        "(binary)".to_string()
    } else {
        format!("+{} -{}", diff.added_lines(), diff.removed_lines())
    };
    format!("{} {path} {counts}", diff.status.code())
}

/// ` (module src, symbol Git::run)`, ` (module src)` or ` (symbol run)`.
fn anchor(learning: &Learning) -> String {
    let parts: Vec<String> = [("module", &learning.module), ("symbol", &learning.symbol)]
        .into_iter()
        .filter_map(|(label, value)| value.as_ref().map(|value| format!("{label} {value}")))
        .collect();
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join(", "))
    }
}

fn under(scope: &str) -> String {
    if scope.is_empty() {
        String::new()
    } else {
        format!(" under '{scope}'")
    }
}

fn counted(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("{n} {noun}")
    } else {
        format!("{n} {noun}s")
    }
}
