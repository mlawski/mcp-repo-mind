//! Learnings anchored to code that a change touches.

use super::model::Learning;
use super::store::{COLUMNS, LearningStore, learning_from_row};
use crate::error::Result;
use crate::index::in_scope;

/// A changed file and the qualified names of the definitions changed in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Touched {
    /// Root-relative path.
    pub path: String,
    pub symbols: Vec<String>,
    /// The file left this path (old side of a rename): every symbol counts as touched.
    pub moved: bool,
}

impl LearningStore {
    /// Valid learnings with a module or a symbol, most recently updated first.
    /// Never creates the database.
    pub fn anchored(&self) -> Result<Vec<Learning>> {
        let sql = format!(
            "SELECT {COLUMNS} FROM learnings l \
             WHERE l.invalidated_at IS NULL AND (l.module IS NOT NULL OR l.symbol IS NOT NULL) \
             ORDER BY l.updated_at DESC, l.id DESC"
        );
        let learnings = self.read(|conn| {
            let mut statement = conn.prepare(&sql)?;
            let learnings = statement
                .query_map([], learning_from_row)?
                .collect::<rusqlite::Result<Vec<Learning>>>()?;
            Ok(learnings)
        })?;
        Ok(learnings.unwrap_or_default())
    }
}

/// The learnings anchored to touched code, in their given order.
///
/// A module must be a touched file or contain one. A symbol must match a
/// definition changed in a touched file, inside the module when both are set.
pub fn related_to(learnings: Vec<Learning>, touched: &[Touched]) -> Vec<Learning> {
    learnings
        .into_iter()
        .filter(|learning| is_related(learning, touched))
        .collect()
}

/// Same name, or one ends with the other after a `::` or `.` separator.
pub fn symbols_match(a: &str, b: &str) -> bool {
    a == b || ends_with_segment(a, b) || ends_with_segment(b, a)
}

fn is_related(learning: &Learning, touched: &[Touched]) -> bool {
    if learning.module.is_none() && learning.symbol.is_none() {
        return false;
    }
    touched.iter().any(|file| {
        let in_module = learning
            .module
            .as_deref()
            .is_none_or(|module| in_scope(&file.path, module));
        let symbol_changed = learning.symbol.as_deref().is_none_or(|symbol| {
            file.moved || file.symbols.iter().any(|name| symbols_match(name, symbol))
        });
        in_module && symbol_changed
    })
}

fn ends_with_segment(long: &str, short: &str) -> bool {
    long.strip_suffix(short)
        .is_some_and(|head| head.ends_with("::") || head.ends_with('.'))
}
