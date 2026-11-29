//! Runs `git` as a read-only subprocess rooted at the workspace.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::{AppError, Result};

/// Longest part of git's stderr quoted in an error, in characters.
const MAX_STDERR_CHARS: usize = 400;

/// Environment variables that would point git at another repository.
const REPO_OVERRIDES: [&str; 4] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
];

/// Runs git commands with the workspace root as working directory.
#[derive(Clone, Debug)]
pub struct Git {
    root: PathBuf,
}

/// A git command that ran to completion (successfully or not).
#[derive(Clone, Debug)]
pub struct Output {
    pub success: bool,
    pub stdout: String,
    pub stderr: String,
}

impl Git {
    pub fn new(root: &Path) -> Git {
        Git {
            root: root.to_path_buf(),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Runs `git <args>`; fails only when git cannot be started.
    pub fn output(&self, args: &[&str]) -> Result<Output> {
        let mut command = Command::new("git");
        command
            .arg("--no-pager")
            .arg("-C")
            .arg(&self.root)
            .args(["-c", "core.quotepath=off"])
            .args(["-c", "color.ui=false"])
            .args(["-c", "core.fsmonitor=false"])
            .args(args)
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_LITERAL_PATHSPECS", "1")
            .env("LC_ALL", "C")
            .stdin(Stdio::null());
        for var in REPO_OVERRIDES {
            command.env_remove(var);
        }
        let output = command.output().map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                AppError::Git("the git executable was not found on PATH; install git".to_string())
            } else {
                AppError::io("running git", e)
            }
        })?;
        Ok(Output {
            success: output.status.success(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }

    /// Runs `git <args>` and returns stdout; a non-zero exit becomes `AppError::Git`.
    pub fn run(&self, args: &[&str]) -> Result<String> {
        let output = self.output(args)?;
        if output.success {
            Ok(output.stdout)
        } else {
            Err(failure(args, &output.stderr))
        }
    }

    /// True if the root is inside a git work tree.
    pub fn is_repo(&self) -> Result<bool> {
        let output = self.output(&["rev-parse", "--is-inside-work-tree"])?;
        Ok(output.success && output.stdout.trim() == "true")
    }

    /// The commit id of `HEAD`, or `None` while the branch has no commits.
    pub fn head(&self) -> Result<Option<String>> {
        let output = self.output(&["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])?;
        let id = output.stdout.trim();
        Ok((output.success && !id.is_empty()).then(|| id.to_string()))
    }

    /// Contents of `rel` (relative to the root) at revision `rev`; `None` if absent there.
    pub fn show_file(&self, rev: &str, rel: &str) -> Result<Option<String>> {
        let object = format!("{rev}:./{rel}");
        let output = self.output(&["cat-file", "blob", &object])?;
        if !output.success {
            return Ok(None);
        }
        Ok(Some(match output.stdout.strip_prefix('\u{feff}') {
            Some(rest) => rest.to_string(),
            None => output.stdout,
        }))
    }
}

fn failure(args: &[&str], stderr: &str) -> AppError {
    let message = stderr.trim();
    let message = match message.char_indices().nth(MAX_STDERR_CHARS) {
        Some((cut, _)) => format!("{}...", &message[..cut]),
        None if message.is_empty() => "no error output".to_string(),
        None => message.to_string(),
    };
    AppError::Git(format!("`git {}` failed: {message}", args.join(" ")))
}
