//! `manage_learnings`: query, store and invalidate project learnings.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use super::args::{clamp_or, parse_args};
use super::registry::{Behavior, Tool, ToolError, ToolSpec};
use crate::context::AppContext;
use crate::memory::model::{
    MAX_BODY_CHARS, MAX_REASON_CHARS, MAX_SYMBOL_CHARS, MAX_TAG_CHARS, MAX_TAGS, MAX_TITLE_CHARS,
};
use crate::memory::{
    Found, Kind, Learning, LearningPatch, NO_REASON, NewLearning, Query, clean_body, clean_reason,
    clean_symbol, clean_tags, clean_title,
};

pub const DEFAULT_LIMIT: usize = 10;
pub const MAX_LIMIT: usize = 50;
/// Body characters shown per learning in a list.
pub const PREVIEW_CHARS: usize = 300;

pub struct LearningsTool {
    ctx: Arc<AppContext>,
}

impl LearningsTool {
    pub fn new(ctx: Arc<AppContext>) -> Self {
        LearningsTool { ctx }
    }
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
enum Args {
    Query(QueryArgs),
    Store(StoreArgs),
    Delete(DeleteArgs),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QueryArgs {
    id: Option<i64>,
    query: Option<String>,
    kind: Option<Kind>,
    module: Option<String>,
    symbol: Option<String>,
    #[serde(default)]
    include_invalidated: bool,
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoreArgs {
    id: Option<i64>,
    title: Option<String>,
    body: Option<String>,
    kind: Option<Kind>,
    module: Option<String>,
    symbol: Option<String>,
    tags: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteArgs {
    id: i64,
    reason: Option<String>,
}

impl Tool for LearningsTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "manage_learnings",
            title: "Project learnings",
            description: "Persistent project memory shared across sessions: decisions, conventions, \
                          bugs and gotchas, optionally tied to a file or directory (module) and a \
                          symbol. action=query searches or lists them; filter by module or symbol \
                          before changing code you have not seen in this session. action=store \
                          records what you learned (title + body), or edits learning `id`. \
                          action=delete invalidates a learning that is no longer true; it stays \
                          visible with include_invalidated=true.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": ["query", "store", "delete"],
                        "description": "query: search or list; store: create or edit; delete: invalidate"
                    },
                    "id": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "query: show this learning in full (other filters are ignored); store: edit it; delete: required"
                    },
                    "query": {
                        "type": "string",
                        "description": "query: words to find in titles, bodies, modules, symbols and tags (any word, prefix match, best match first)"
                    },
                    "title": {
                        "type": "string",
                        "maxLength": MAX_TITLE_CHARS,
                        "description": "store: one-line summary"
                    },
                    "body": {
                        "type": "string",
                        "maxLength": MAX_BODY_CHARS,
                        "description": "store: the details - what, why, and how to apply it"
                    },
                    "kind": {
                        "type": "string",
                        "enum": Kind::ALL.map(Kind::as_str),
                        "description": "query: only this kind; store: the category (default note)"
                    },
                    "module": {
                        "type": "string",
                        "description": "Root-relative file or directory. query: learnings on it, inside it or on a parent directory; store: what the learning applies to (empty clears it)"
                    },
                    "symbol": {
                        "type": "string",
                        "maxLength": MAX_SYMBOL_CHARS,
                        "description": "Symbol name such as Git::run. query: also matches names ending with ::name or .name; store: what the learning applies to (empty clears it)"
                    },
                    "tags": {
                        "type": "array",
                        "items": { "type": "string", "maxLength": MAX_TAG_CHARS },
                        "maxItems": MAX_TAGS,
                        "description": "store: keywords such as [\"perf\", \"cache\"]"
                    },
                    "include_invalidated": {
                        "type": "boolean",
                        "default": false,
                        "description": "query: also list invalidated learnings"
                    },
                    "limit": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": MAX_LIMIT,
                        "default": DEFAULT_LIMIT,
                        "description": "query: maximum learnings listed"
                    },
                    "reason": {
                        "type": "string",
                        "maxLength": MAX_REASON_CHARS,
                        "description": "delete: why the learning is no longer true"
                    }
                },
                "required": ["action"],
                "additionalProperties": false
            }),
            behavior: Behavior::Mutating {
                destructive: true,
                idempotent: false,
            },
        }
    }

    fn call(&self, args: Value) -> Result<String, ToolError> {
        match parse_args(args)? {
            Args::Query(args) => self.query(args),
            Args::Store(args) => self.store(args),
            Args::Delete(args) => self.delete(args),
        }
    }
}

impl LearningsTool {
    fn query(&self, args: QueryArgs) -> Result<String, ToolError> {
        if let Some(id) = args.id {
            let learning = self.ctx.learnings.get(id)?.ok_or_else(|| unknown(id))?;
            return Ok(render(&learning, None));
        }
        let module = match args.module.as_deref() {
            Some(path) => self.module(path)?,
            None => None,
        };
        let symbol = match args.symbol.as_deref() {
            Some(text) => clean_symbol(text)?,
            None => None,
        };
        let text = args
            .query
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        let query = Query {
            text,
            kind: args.kind,
            module,
            symbol,
            include_invalidated: args.include_invalidated,
            limit: clamp_or(args.limit, DEFAULT_LIMIT, 1, MAX_LIMIT),
        };
        let found = self.ctx.learnings.search(&query)?;
        Ok(list(&query, &found))
    }

    fn store(&self, args: StoreArgs) -> Result<String, ToolError> {
        let title = args.title.as_deref().map(clean_title).transpose()?;
        let body = args.body.as_deref().map(clean_body).transpose()?;
        let module = match args.module.as_deref() {
            Some(path) => Some(self.module(path)?),
            None => None,
        };
        let symbol = args.symbol.as_deref().map(clean_symbol).transpose()?;
        let tags = args.tags.as_deref().map(clean_tags).transpose()?;

        if let Some(id) = args.id {
            let patch = LearningPatch {
                kind: args.kind,
                title,
                body,
                module,
                symbol,
                tags,
            };
            let learning = self.ctx.learnings.update(id, &patch)?;
            return Ok(format!(
                "Updated learning #{id}:\n{}",
                render(&learning, None)
            ));
        }
        let (Some(title), Some(body)) = (title, body) else {
            return Err(ToolError::InvalidArgs(
                "action=store needs title and body (pass id to edit an existing learning)"
                    .to_string(),
            ));
        };
        let new = NewLearning {
            kind: args.kind.unwrap_or(Kind::Note),
            title,
            body,
            module: module.flatten(),
            symbol: symbol.flatten(),
            tags: tags.unwrap_or_default(),
        };
        let saved = self.ctx.learnings.store(&new)?;
        Ok(if saved.created {
            format!("Stored learning #{}.\n", saved.id)
        } else {
            format!(
                "Updated learning #{}: a valid learning with the same title, module and symbol \
                 already existed.\n",
                saved.id
            )
        })
    }

    fn delete(&self, args: DeleteArgs) -> Result<String, ToolError> {
        let reason = clean_reason(args.reason.as_deref())?;
        let (learning, newly) = self.ctx.learnings.invalidate(args.id, &reason)?;
        if newly {
            return Ok(format!(
                "Invalidated learning #{}: {}\n",
                learning.id, learning.title
            ));
        }
        let at = learning.invalidated_at.as_deref().unwrap_or_default();
        let reason = learning.invalid_reason.as_deref().unwrap_or(NO_REASON);
        Ok(format!(
            "Learning #{} was already invalidated on {}: {reason}\n",
            learning.id,
            date(at)
        ))
    }

    /// Root-relative module path; `None` for the repository root.
    fn module(&self, path: &str) -> Result<Option<String>, ToolError> {
        let module = self.ctx.workspace.normalize(path)?;
        Ok((!module.is_empty()).then_some(module))
    }
}

fn list(query: &Query, found: &Found) -> String {
    if found.stored == 0 {
        return "No learnings stored yet. Record decisions, conventions, bugs and gotchas \
                with action=store.\n"
            .to_string();
    }
    let filters = describe(query);
    if found.total == 0 {
        return if filters.is_empty() {
            format!(
                "No valid learnings; {} invalidated (pass include_invalidated=true to see them).\n",
                found.stored
            )
        } else {
            format!("No learnings match{filters}.\n")
        };
    }
    let mut out = format!("{}{filters}:\n", counted(found.total, "learning"));
    for learning in &found.learnings {
        out.push('\n');
        out.push_str(&render(learning, Some(PREVIEW_CHARS)));
    }
    let rest = found.total.saturating_sub(found.learnings.len());
    if rest > 0 {
        out.push_str(&format!(
            "\n... {rest} more (raise limit or narrow the query)\n"
        ));
    }
    out
}

/// ` (query 'x', kind bug, ...)`, or empty without filters.
fn describe(query: &Query) -> String {
    let mut parts = Vec::new();
    if let Some(text) = &query.text {
        parts.push(format!("query '{text}'"));
    }
    if let Some(kind) = query.kind {
        parts.push(format!("kind {}", kind.as_str()));
    }
    if let Some(module) = &query.module {
        parts.push(format!("module '{module}'"));
    }
    if let Some(symbol) = &query.symbol {
        parts.push(format!("symbol '{symbol}'"));
    }
    if query.include_invalidated {
        parts.push("including invalidated".to_string());
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join(", "))
    }
}

/// A learning as text; `preview` caps the body at that many characters.
fn render(learning: &Learning, preview: Option<usize>) -> String {
    let mut out = format!(
        "#{} [{}] {}",
        learning.id,
        learning.kind.as_str(),
        learning.title
    );
    if let Some(at) = &learning.invalidated_at {
        let reason = learning.invalid_reason.as_deref().unwrap_or(NO_REASON);
        out.push_str(&format!(" (INVALIDATED {}: {reason})", date(at)));
    }
    out.push('\n');

    let mut meta: Vec<String> = Vec::new();
    meta.extend(learning.module.clone());
    meta.extend(learning.symbol.clone());
    if !learning.tags.is_empty() {
        meta.push(format!("tags: {}", learning.tags.join(", ")));
    }
    meta.push(format!("updated {}", date(&learning.updated_at)));
    out.push_str(&format!("  {}\n", meta.join(" | ")));

    let (body, rest) = match preview {
        Some(max) => cut(&learning.body, max),
        None => (learning.body.as_str(), 0),
    };
    for line in body.lines() {
        if line.is_empty() {
            out.push('\n');
        } else {
            out.push_str(&format!("  {line}\n"));
        }
    }
    if rest > 0 {
        out.push_str(&format!(
            "  ... {rest} more characters (action=query id={})\n",
            learning.id
        ));
    }
    out
}

/// The first `max` characters of `text` (trailing whitespace trimmed) and
/// how many characters were left out.
fn cut(text: &str, max: usize) -> (&str, usize) {
    match text.char_indices().nth(max) {
        Some((end, _)) => {
            let shown = text[..end].trim_end();
            (shown, text.chars().count() - shown.chars().count())
        }
        None => (text, 0),
    }
}

/// `YYYY-MM-DD` of a stored `YYYY-MM-DDTHH:MM:SSZ` timestamp.
fn date(at: &str) -> &str {
    at.get(..10).unwrap_or(at)
}

fn unknown(id: i64) -> ToolError {
    ToolError::InvalidArgs(format!("no learning with id {id}"))
}

fn counted(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("{n} {noun}")
    } else {
        format!("{n} {noun}s")
    }
}
