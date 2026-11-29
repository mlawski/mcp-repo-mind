//! The served repository: root handling and file discovery.

pub mod paths;
pub mod walk;

pub use paths::Workspace;
pub use walk::{SourceFile, WalkOptions, WalkResult, walk};
