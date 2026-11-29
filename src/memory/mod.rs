//! Persistent project learnings in a local SQLite database.

pub mod fts;
pub mod ledger;
pub mod model;
pub mod related;
pub mod schema;
pub mod search;
pub mod store;

pub use ledger::SavingsRow;
pub use model::{
    Kind, Learning, LearningPatch, NO_REASON, NewLearning, clean_body, clean_reason, clean_symbol,
    clean_tags, clean_title,
};
pub use related::{Touched, related_to, symbols_match};
pub use search::{Found, Query};
pub use store::{LearningStore, Saved};

use crate::error::AppError;

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        AppError::Db(error.to_string())
    }
}
