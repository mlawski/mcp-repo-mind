//! Supported languages: detection, grammars and tag queries.

mod detect;
pub mod grammar;
pub mod queries;
pub mod query;
pub mod spec;

pub use detect::Lang;
