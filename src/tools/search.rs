//! `search_symbols`: fuzzy lookup of definitions across the index.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use super::args::{clamp_or, parse_args};
use super::fuzzy::fuzzy_score;
use super::registry::{Behavior, Tool, ToolError, ToolSpec};
use super::shared::{kind_arg, kind_matches, kind_schema, name_parts, scope_arg, snippet};
use crate::context::AppContext;
use crate::index::{DefId, in_scope};
use crate::render::line_label;

pub const DEFAULT_LIMIT: usize = 20;
pub const MAX_LIMIT: usize = 200;

pub struct SearchSymbolsTool {
    ctx: Arc<AppContext>,
}

impl SearchSymbolsTool {
    pub fn new(ctx: Arc<AppContext>) -> Self {
        SearchSymbolsTool { ctx }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    query: String,
    kind: Option<String>,
    path: Option<String>,
    limit: Option<usize>,
}

impl Tool for SearchSymbolsTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "search_symbols",
            title: "Search symbols",
            description: "Fast fuzzy search over all indexed definitions (exact > prefix > \
                          substring > abbreviation such as gc for getConfig), ties broken by \
                          importance. One line per hit: path:lines kind name | signature.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Name or fragment; Type.method searches qualified names" },
                    "kind": kind_schema(),
                    "path": { "type": "string", "description": "Limit to this file or directory" },
                    "limit": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": MAX_LIMIT,
                        "default": DEFAULT_LIMIT
                    }
                },
                "required": ["query"],
                "additionalProperties": false
            }),
            behavior: Behavior::ReadOnly,
        }
    }

    fn call(&self, args: Value) -> Result<String, ToolError> {
        let args: Args = parse_args(args)?;
        let query = args.query.trim();
        if query.is_empty() {
            return Err(ToolError::InvalidArgs(
                "query must not be empty".to_string(),
            ));
        }
        let scope = scope_arg(&self.ctx, args.path.as_deref())?;
        let kind = kind_arg(args.kind.as_deref())?;
        let limit = clamp_or(args.limit, DEFAULT_LIMIT, 1, MAX_LIMIT);

        let index = self.ctx.index.current();
        let accept = |id: DefId| {
            in_scope(&index.files[id.file].rel, &scope) && kind_matches(kind, index.def(id).kind)
        };
        let mut hits: Vec<(u32, DefId)> = Vec::new();
        if query.contains("::") || query.contains('.') {
            let wanted = name_parts(query).join(".");
            for (file_no, file) in index.files.iter().enumerate() {
                for (def_no, def) in file.defs.iter().enumerate() {
                    let id = DefId {
                        file: file_no,
                        def: def_no,
                    };
                    let qualified = name_parts(&def.qualified).join(".");
                    if let Some(score) = fuzzy_score(&wanted, &qualified)
                        && accept(id)
                    {
                        hits.push((score, id));
                    }
                }
            }
        } else {
            for (name, ids) in index.names() {
                if let Some(score) = fuzzy_score(query, name) {
                    hits.extend(ids.iter().filter(|&&id| accept(id)).map(|&id| (score, id)));
                }
            }
        }
        if hits.is_empty() {
            let place = if scope.is_empty() {
                String::new()
            } else {
                format!(" under '{scope}'")
            };
            return Ok(format!("No symbols match '{query}'{place}.\n"));
        }

        let ranking = self.ctx.ranks.get(&index, &scope);
        let importance: HashMap<DefId, f64> = ranking
            .symbols
            .iter()
            .map(|ranked| (ranked.id, ranked.score))
            .collect();
        let weight = |id: &DefId| importance.get(id).copied().unwrap_or(0.0);
        hits.sort_by(|a, b| {
            Reverse(a.0)
                .cmp(&Reverse(b.0))
                .then_with(|| weight(&b.1).total_cmp(&weight(&a.1)))
                .then(a.1.cmp(&b.1))
        });

        let total = hits.len();
        let noun = if total == 1 {
            "symbol matches"
        } else {
            "symbols match"
        };
        let mut out = format!("{total} {noun} '{query}'");
        if total > limit {
            out.push_str(&format!(" (showing {limit})"));
        }
        out.push('\n');
        for &(_, id) in hits.iter().take(limit) {
            let def = index.def(id);
            out.push_str(&format!(
                "{}:{} {} {} | {}\n",
                index.files[id.file].rel,
                line_label(&def.span),
                def.kind.name(),
                def.qualified,
                snippet(&def.signature)
            ));
        }
        Ok(out)
    }
}
