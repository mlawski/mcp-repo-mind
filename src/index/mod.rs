//! Workspace index: parsed definitions and reference counts for every file.

pub mod build;
pub mod manager;
pub mod model;

pub use build::{build, refresh};
pub use manager::{DEFAULT_DEBOUNCE, IndexManager};
pub use model::{DefId, FileIndex, Index, RefCount, in_scope};
