//! Compiled tag queries with capture roles, cached per language.
//!
//! Capture conventions (all `.scm` files follow them):
//! `@def.<kind>` whole definition, `@name` its name, `@body` its body,
//! `@scope` explicit enclosing name, `@ref.call` call-position identifier,
//! `@_x` ignored helper.

use std::sync::OnceLock;

use tree_sitter::Query;

use super::{Lang, grammar, queries};
use crate::error::{AppError, Result};
use crate::parse::SymbolKind;

/// What a query capture means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Def(SymbolKind),
    Name,
    Body,
    Scope,
    Call,
    Ignore,
}

impl Role {
    /// Maps a capture name (without `@`) to its role.
    pub fn from_capture(name: &str) -> Option<Role> {
        if let Some(kind) = name.strip_prefix("def.") {
            return SymbolKind::parse(kind).map(Role::Def);
        }
        match name {
            "name" => Some(Role::Name),
            "body" => Some(Role::Body),
            "scope" => Some(Role::Scope),
            "ref.call" => Some(Role::Call),
            _ if name.starts_with('_') => Some(Role::Ignore),
            _ => None,
        }
    }
}

/// A compiled tag query plus the role of each capture index.
pub struct TagQuery {
    pub query: Query,
    pub roles: Vec<Role>,
}

impl TagQuery {
    /// Compiles `source` for `lang`; errors name the language and line.
    pub fn compile(lang: Lang, source: &str) -> Result<TagQuery, String> {
        let query = Query::new(&grammar::language(lang), source).map_err(|e| {
            format!(
                "{} tag query, line {}: {}",
                lang.name(),
                e.row + 1,
                e.message
            )
        })?;
        let roles = query
            .capture_names()
            .iter()
            .map(|name| {
                Role::from_capture(name)
                    .ok_or_else(|| format!("{} tag query: unknown capture @{name}", lang.name()))
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(TagQuery { query, roles })
    }
}

static CACHE: [OnceLock<Result<TagQuery, String>>; Lang::ALL.len()] =
    [const { OnceLock::new() }; Lang::ALL.len()];

/// Returns the compiled tag query for `lang`, compiling it on first use.
pub fn tag_query(lang: Lang) -> Result<&'static TagQuery> {
    CACHE[lang as usize]
        .get_or_init(|| match queries::source(lang) {
            Some(source) => TagQuery::compile(lang, source),
            None => Err(format!("no tag query for {}", lang.name())),
        })
        .as_ref()
        .map_err(|e| AppError::Parse(e.clone()))
}
