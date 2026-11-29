//! mcp-repo-mind: a local Model Context Protocol server that combines
//! Tree-sitter repository maps with persistent project learnings.

pub mod app;
pub mod cli;
pub mod context;
pub mod error;
pub mod git;
pub mod index;
pub mod lang;
pub mod log;
pub mod mcp;
pub mod memory;
pub mod parse;
pub mod rank;
pub mod render;
pub mod savings;
pub mod tools;
pub mod workspace;

pub use app::run;
