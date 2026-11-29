//! Crate-wide error type.

use std::io;

/// Every fallible internal API returns this error.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// Bad command-line usage.
    #[error("{0}")]
    Usage(String),
    /// I/O failure with a human-readable context such as "reading src/main.rs".
    #[error("{context}: {source}")]
    Io {
        context: String,
        #[source]
        source: io::Error,
    },
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// Bad user input: path outside the workspace, unknown symbol, ...
    #[error("{0}")]
    InvalidInput(String),
    /// Tree-sitter grammar or query failure (phase 3).
    #[error("parser error: {0}")]
    Parse(String),
    /// `git` invocation failure (phase 8).
    #[error("git error: {0}")]
    Git(String),
    /// SQLite failure (phase 9).
    #[error("database error: {0}")]
    Db(String),
}

impl AppError {
    pub fn io(context: impl Into<String>, source: io::Error) -> Self {
        AppError::Io {
            context: context.into(),
            source,
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        AppError::InvalidInput(message.into())
    }
}

/// Crate-wide result alias.
pub type Result<T, E = AppError> = std::result::Result<T, E>;
