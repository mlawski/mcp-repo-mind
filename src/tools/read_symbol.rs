//! `read_symbol_source`: exact source of definitions, found by name.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use super::args::{clamp_or, parse_args};
use super::registry::{Behavior, Tool, ToolError, ToolSpec};
use super::shared::{
    LoadedFile, kind_arg, kind_matches, kind_schema, load_file, name_parts, qualified_matches,
    scope_arg,
};
use crate::context::AppContext;
use crate::index::in_scope;
use crate::lang::spec::spec;
use crate::parse::Def;

pub const DEFAULT_MATCHES: usize = 3;
pub const MAX_MATCHES: usize = 10;
/// Longest definition printed in full; longer ones are cut with a note.
pub const MAX_SYMBOL_LINES: usize = 400;
/// Matches beyond `max_matches` that are still listed by location.
const MAX_OTHERS_LISTED: usize = 20;

pub struct ReadSymbolTool {
    ctx: Arc<AppContext>,
}

impl ReadSymbolTool {
    pub fn new(ctx: Arc<AppContext>) -> Self {
        ReadSymbolTool { ctx }
    }

    /// Files that may define `last` (or `full`), in index order.
    fn candidate_files(&self, last: &str, full: &str, scope: &str) -> Vec<String> {
        let index = self.ctx.index.current();
        let mut files: Vec<String> = index
            .defs_named(last)
            .iter()
            .chain(index.defs_named(full))
            .map(|id| index.files[id.file].rel.clone())
            .filter(|rel| in_scope(rel, scope))
            .collect();
        if !scope.is_empty() && self.ctx.workspace.absolute(scope).is_file() {
            files.push(scope.to_string());
        }
        files.sort();
        files.dedup();
        files
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    name: String,
    path: Option<String>,
    kind: Option<String>,
    max_matches: Option<usize>,
}

impl Tool for ReadSymbolTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "read_symbol_source",
            title: "Read symbol source",
            description: "Exact source of a definition (function, method, class, struct, impl, ...) \
                          by name, with its doc comments and attributes. Accepts qualified names \
                          such as Server::start or Store.add. Use instead of reading whole files.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Symbol name, optionally qualified: start, Server::start, Store.add" },
                    "path": { "type": "string", "description": "Limit to this file or directory" },
                    "kind": kind_schema(),
                    "max_matches": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": MAX_MATCHES,
                        "default": DEFAULT_MATCHES
                    }
                },
                "required": ["name"],
                "additionalProperties": false
            }),
            behavior: Behavior::ReadOnly,
        }
    }

    fn call(&self, args: Value) -> Result<String, ToolError> {
        let args: Args = parse_args(args)?;
        let parts = name_parts(&args.name);
        let Some(&last) = parts.last() else {
            return Err(ToolError::InvalidArgs("name must not be empty".to_string()));
        };
        let scope = scope_arg(&self.ctx, args.path.as_deref())?;
        let kind = kind_arg(args.kind.as_deref())?;
        let limit = clamp_or(args.max_matches, DEFAULT_MATCHES, 1, MAX_MATCHES);

        let files: Vec<LoadedFile> = self
            .candidate_files(last, args.name.trim(), &scope)
            .iter()
            .filter_map(|rel| load_file(&self.ctx, rel).ok())
            .collect();
        let mut found: Vec<(bool, usize, usize)> = Vec::new();
        for (file_no, file) in files.iter().enumerate() {
            for (def_no, def) in file.parsed.defs.iter().enumerate() {
                if kind_matches(kind, def.kind) && qualified_matches(&def.qualified, &parts) {
                    let exact = name_parts(&def.qualified) == parts;
                    found.push((!exact, file_no, def_no));
                }
            }
        }
        if found.is_empty() {
            let place = if scope.is_empty() {
                String::new()
            } else {
                format!(" under '{scope}'")
            };
            return Err(ToolError::Failed(format!(
                "no definition named '{}'{place}; try search_symbols for fuzzy matches",
                args.name.trim()
            )));
        }
        found.sort_unstable();

        let mut out = String::new();
        for &(_, file_no, def_no) in found.iter().take(limit) {
            let file = &files[file_no];
            push_source(&mut out, file, &file.parsed.defs[def_no]);
            out.push('\n');
        }
        let others = &found[limit.min(found.len())..];
        if !others.is_empty() {
            let noun = if others.len() == 1 {
                "match"
            } else {
                "matches"
            };
            out.push_str(&format!(
                "{} more {noun} (narrow with path, kind or a qualified name like Type::method):\n",
                others.len()
            ));
            for &(_, file_no, def_no) in others.iter().take(MAX_OTHERS_LISTED) {
                let file = &files[file_no];
                out.push_str(&header(file, &file.parsed.defs[def_no]));
            }
        }
        Ok(out)
    }
}

/// `src/geo.rs:L3-7 struct Point` followed by a line break.
fn header(file: &LoadedFile, def: &Def) -> String {
    let (first, last) = line_range(file, def);
    let label = if last > first {
        format!("L{first}-{last}")
    } else {
        format!("L{first}")
    };
    format!(
        "{}:{label} {} {}\n",
        file.rel,
        def.kind.name(),
        def.qualified
    )
}

/// 1-based lines to print: leading comments/attributes through the definition's end.
fn line_range(file: &LoadedFile, def: &Def) -> (usize, usize) {
    let lines: Vec<&str> = file.source.lines().collect();
    let prefixes = spec(file.lang).comment_prefixes;
    let mut first = def.span.start_line.max(1);
    while first > 1 {
        let above = lines.get(first - 2).map_or("", |line| line.trim_start());
        let is_leading = !above.is_empty()
            && !above.starts_with("//!")
            && !above.starts_with("#!")
            && prefixes.iter().any(|prefix| above.starts_with(prefix));
        if !is_leading {
            break;
        }
        first -= 1;
    }
    (first, def.span.end_line.min(lines.len()).max(first))
}

fn push_source(out: &mut String, file: &LoadedFile, def: &Def) {
    let (first, last) = line_range(file, def);
    out.push_str(&header(file, def));
    let shown_last = last.min(first + MAX_SYMBOL_LINES - 1);
    for line in file
        .source
        .lines()
        .skip(first - 1)
        .take(shown_last + 1 - first)
    {
        out.push_str(line);
        out.push('\n');
    }
    if shown_last < last {
        out.push_str(&format!(
            "... {} more lines (L{}-{last}); use get_file_skeleton to pick a nested symbol\n",
            last - shown_last,
            shown_last + 1
        ));
    }
}
