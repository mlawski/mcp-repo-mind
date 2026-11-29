//! Finding learnings: bm25-ranked full-text search plus filters.

use std::iter;

use rusqlite::params_from_iter;
use rusqlite::types::Value;

use super::fts::match_expression;
use super::model::{Kind, Learning};
use super::store::{COLUMNS, LearningStore, learning_from_row};
use crate::error::{AppError, Result};

/// Learnings returned when `Query::limit` is not changed.
pub const DEFAULT_LIMIT: usize = 10;

/// bm25 weights of the FTS columns, in table order: title, body, module, symbol, tags.
const BM25_WEIGHTS: &str = "4.0, 1.0, 2.0, 3.0, 2.0";

/// What to look for. Every field that is set narrows the result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    /// Free text; any word may match, as a prefix. Ranked best match first;
    /// without text, most recently updated first.
    pub text: Option<String>,
    pub kind: Option<Kind>,
    /// Root-relative file or directory: matches learnings on it, inside it,
    /// or on a directory that contains it.
    pub module: Option<String>,
    /// Matches the same name, or one that ends with it after `::` or `.`
    /// (in either direction): `run` ~ `Git::run`.
    pub symbol: Option<String>,
    pub include_invalidated: bool,
    /// Maximum number of learnings returned (at least 1).
    pub limit: usize,
}

impl Default for Query {
    fn default() -> Self {
        Query {
            text: None,
            kind: None,
            module: None,
            symbol: None,
            include_invalidated: false,
            limit: DEFAULT_LIMIT,
        }
    }
}

/// Result of `LearningStore::search`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub learnings: Vec<Learning>,
    /// Matching learnings, including those beyond the limit.
    pub total: usize,
    /// Learnings in the database (valid or not), regardless of the query.
    pub stored: usize,
}

impl LearningStore {
    /// Runs `query`. Never creates the database; without one the result is empty.
    pub fn search(&self, query: &Query) -> Result<Found> {
        let text = query
            .text
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty());
        let expression = match text {
            Some(text) => Some(match_expression(text).ok_or_else(|| {
                AppError::invalid(format!("query '{text}' contains no searchable words"))
            })?),
            None => None,
        };

        let mut values: Vec<Value> = Vec::new();
        let mut filters: Vec<String> = Vec::new();
        let from = match expression {
            Some(expression) => {
                let p = bind(&mut values, expression);
                filters.push(format!("learnings_fts MATCH {p}"));
                "learnings_fts JOIN learnings l ON l.id = learnings_fts.rowid"
            }
            None => "learnings l",
        };
        if !query.include_invalidated {
            filters.push("l.invalidated_at IS NULL".to_string());
        }
        if let Some(kind) = query.kind {
            let p = bind(&mut values, kind.as_str().to_string());
            filters.push(format!("l.kind = {p}"));
        }
        if let Some(module) = &query.module {
            let p = bind(&mut values, module.clone());
            filters.push(format!(
                "(l.module = {p} \
                 OR substr(l.module, 1, length({p}) + 1) = {p} || '/' \
                 OR substr({p}, 1, length(l.module) + 1) = l.module || '/')"
            ));
        }
        if let Some(symbol) = &query.symbol {
            let p = bind(&mut values, symbol.clone());
            filters.push(format!(
                "(l.symbol = {p} \
                 OR substr(l.symbol, -length({p}) - 2) = '::' || {p} \
                 OR substr(l.symbol, -length({p}) - 1) = '.' || {p} \
                 OR substr({p}, -length(l.symbol) - 2) = '::' || l.symbol \
                 OR substr({p}, -length(l.symbol) - 1) = '.' || l.symbol)"
            ));
        }
        let condition = if filters.is_empty() {
            String::new()
        } else {
            format!(" WHERE {}", filters.join(" AND "))
        };
        let order = if text.is_some() {
            format!("bm25(learnings_fts, {BM25_WEIGHTS}), l.updated_at DESC, l.id DESC")
        } else {
            "l.updated_at DESC, l.id DESC".to_string()
        };
        let limit = Value::from(i64::try_from(query.limit.max(1)).unwrap_or(i64::MAX));
        let count_sql = format!("SELECT count(*) FROM {from}{condition}");
        let page_sql = format!(
            "SELECT {COLUMNS} FROM {from}{condition} ORDER BY {order} LIMIT ?{}",
            values.len() + 1
        );

        let found = self.read(|conn| {
            let total: i64 =
                conn.query_row(&count_sql, params_from_iter(values.iter()), |row| {
                    row.get(0)
                })?;
            let stored: i64 =
                conn.query_row("SELECT count(*) FROM learnings", [], |row| row.get(0))?;
            let mut statement = conn.prepare(&page_sql)?;
            let learnings = statement
                .query_map(
                    params_from_iter(values.iter().chain(iter::once(&limit))),
                    learning_from_row,
                )?
                .collect::<rusqlite::Result<Vec<Learning>>>()?;
            Ok(Found {
                learnings,
                total: usize::try_from(total).unwrap_or_default(),
                stored: usize::try_from(stored).unwrap_or_default(),
            })
        })?;
        Ok(found.unwrap_or_default())
    }
}

/// Appends a bound value and returns its placeholder (`?N`).
fn bind(values: &mut Vec<Value>, value: impl Into<Value>) -> String {
    values.push(value.into());
    format!("?{}", values.len())
}
