//! Read-only access to the workspace's git repository.

pub mod changes;
pub mod diff;
pub mod history;
pub mod run;
pub mod symbols;

pub use changes::{ChangeSet, FileChange, file_change, worktree_changes};
pub use diff::{FileDiff, FileStatus, Hunk, parse_diff};
pub use history::{Commit, commit_changes, recent_commits};
pub use run::{Git, Output};
pub use symbols::{Change, ChangedSymbol, changed_symbols, touched};
