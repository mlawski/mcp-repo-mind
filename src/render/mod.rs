//! Token-efficient text renderings: file skeletons and the ranked repo map.

pub mod repo_map;
pub mod skeleton;
pub mod text;

pub use repo_map::{DEFAULT_MAP_TOKENS, render_repo_map};
pub use skeleton::render_skeleton;
pub use text::{estimate_tokens, line_label, span_lines};
