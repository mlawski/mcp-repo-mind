//! Learning records and validation of user-supplied fields.

use serde::Deserialize;

use crate::error::{AppError, Result};

pub const MAX_TITLE_CHARS: usize = 200;
pub const MAX_BODY_CHARS: usize = 4000;
pub const MAX_SYMBOL_CHARS: usize = 200;
pub const MAX_REASON_CHARS: usize = 500;
pub const MAX_TAGS: usize = 10;
pub const MAX_TAG_CHARS: usize = 32;
/// Reason recorded when a learning is invalidated without one.
pub const NO_REASON: &str = "no reason given";

/// Category of a learning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// An architectural or design choice and its rationale.
    Decision,
    /// A rule the code base follows (naming, layering, error handling, ...).
    Convention,
    /// A defect: its cause, its fix, how to recognize it.
    Bug,
    /// A surprising behavior or trap.
    Gotcha,
    /// Anything else.
    Note,
}

impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Decision,
        Kind::Convention,
        Kind::Bug,
        Kind::Gotcha,
        Kind::Note,
    ];

    /// The lowercase name used in the database and in tool arguments.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Decision => "decision",
            Kind::Convention => "convention",
            Kind::Bug => "bug",
            Kind::Gotcha => "gotcha",
            Kind::Note => "note",
        }
    }

    /// Parses a lowercase name.
    pub fn parse(text: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.as_str() == text)
    }
}

/// A stored learning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Learning {
    pub id: i64,
    pub kind: Kind,
    /// One line.
    pub title: String,
    pub body: String,
    /// Root-relative file or directory the learning is about.
    pub module: Option<String>,
    /// Qualified symbol name the learning is about.
    pub symbol: Option<String>,
    pub tags: Vec<String>,
    /// UTC timestamps formatted `YYYY-MM-DDTHH:MM:SSZ`.
    pub created_at: String,
    pub updated_at: String,
    /// Set once the learning was invalidated (soft-deleted).
    pub invalidated_at: Option<String>,
    pub invalid_reason: Option<String>,
}

impl Learning {
    pub fn is_valid(&self) -> bool {
        self.invalidated_at.is_none()
    }
}

/// A validated learning to insert.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewLearning {
    pub kind: Kind,
    pub title: String,
    pub body: String,
    pub module: Option<String>,
    pub symbol: Option<String>,
    pub tags: Vec<String>,
}

/// Validated edits. `None` keeps a field; for `module` and `symbol`,
/// `Some(None)` clears it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LearningPatch {
    pub kind: Option<Kind>,
    pub title: Option<String>,
    pub body: Option<String>,
    pub module: Option<Option<String>>,
    pub symbol: Option<Option<String>>,
    pub tags: Option<Vec<String>>,
}

impl LearningPatch {
    pub fn is_empty(&self) -> bool {
        *self == LearningPatch::default()
    }

    /// The editable fields of `learning` with this patch applied.
    pub fn apply(&self, learning: &Learning) -> NewLearning {
        NewLearning {
            kind: self.kind.unwrap_or(learning.kind),
            title: self.title.clone().unwrap_or_else(|| learning.title.clone()),
            body: self.body.clone().unwrap_or_else(|| learning.body.clone()),
            module: self
                .module
                .clone()
                .unwrap_or_else(|| learning.module.clone()),
            symbol: self
                .symbol
                .clone()
                .unwrap_or_else(|| learning.symbol.clone()),
            tags: self.tags.clone().unwrap_or_else(|| learning.tags.clone()),
        }
    }
}

/// One line: whitespace runs (including newlines) collapse to one space.
pub fn clean_title(text: &str) -> Result<String> {
    let title = single_line(text);
    check_length("title", &title, MAX_TITLE_CHARS)?;
    Ok(title)
}

/// Line endings become `\n`; surrounding whitespace is trimmed.
pub fn clean_body(text: &str) -> Result<String> {
    let body = text.replace("\r\n", "\n").trim().to_string();
    check_length("body", &body, MAX_BODY_CHARS)?;
    Ok(body)
}

/// One line; blank means "no symbol".
pub fn clean_symbol(text: &str) -> Result<Option<String>> {
    let symbol = single_line(text);
    if symbol.is_empty() {
        return Ok(None);
    }
    check_length("symbol", &symbol, MAX_SYMBOL_CHARS)?;
    Ok(Some(symbol))
}

/// One line; missing or blank becomes `NO_REASON`.
pub fn clean_reason(text: Option<&str>) -> Result<String> {
    let reason = single_line(text.unwrap_or_default());
    if reason.is_empty() {
        return Ok(NO_REASON.to_string());
    }
    check_length("reason", &reason, MAX_REASON_CHARS)?;
    Ok(reason)
}

/// Splits every entry on commas and whitespace, lowercases, drops a leading
/// `#`, removes blanks and duplicates (first occurrence wins).
pub fn clean_tags(tags: &[String]) -> Result<Vec<String>> {
    let mut clean: Vec<String> = Vec::new();
    let words = tags
        .iter()
        .flat_map(|entry| entry.split(|c: char| c == ',' || c.is_whitespace()));
    for word in words {
        let tag = word.trim_start_matches('#').to_lowercase();
        if tag.is_empty() || clean.contains(&tag) {
            continue;
        }
        if tag.chars().any(char::is_control) {
            return Err(AppError::invalid(format!(
                "tag {tag:?} contains a control character"
            )));
        }
        if tag.chars().count() > MAX_TAG_CHARS {
            return Err(AppError::invalid(format!(
                "tag '{tag}' is longer than {MAX_TAG_CHARS} characters"
            )));
        }
        clean.push(tag);
    }
    if clean.len() > MAX_TAGS {
        return Err(AppError::invalid(format!(
            "at most {MAX_TAGS} tags are allowed, got {}",
            clean.len()
        )));
    }
    Ok(clean)
}

fn single_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn check_length(field: &str, text: &str, max: usize) -> Result<()> {
    if text.is_empty() {
        return Err(AppError::invalid(format!("{field} must not be empty")));
    }
    let chars = text.chars().count();
    if chars > max {
        return Err(AppError::invalid(format!(
            "{field} has {chars} characters; the limit is {max}"
        )));
    }
    Ok(())
}
