//! `find_references`: usage sites of an identifier across the workspace.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use super::args::{clamp_or, parse_args};
use super::registry::{Behavior, Tool, ToolError, ToolSpec};
use super::shared::{LoadedFile, load_file, name_parts, qualified_matches, scope_arg, snippet};
use crate::context::AppContext;
use crate::index::{Index, in_scope};
use crate::parse::{Def, RefKind};
use crate::render::line_label;

pub const DEFAULT_RESULTS: usize = 50;
pub const MAX_RESULTS: usize = 500;
const MAX_CANDIDATES: usize = 10;

pub struct FindReferencesTool {
    ctx: Arc<AppContext>,
}

impl FindReferencesTool {
    pub fn new(ctx: Arc<AppContext>) -> Self {
        FindReferencesTool { ctx }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    name: String,
    path: Option<String>,
    include_definitions: Option<bool>,
    max_results: Option<usize>,
}

impl Tool for FindReferencesTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "find_references",
            title: "Find references",
            description: "Call sites and usages of a symbol across the workspace as \
                          path:line:col kind in Enclosing: source line. Matches by identifier \
                          name (last segment of Type::method), not resolved bindings. Reports \
                          ambiguous names with candidate definitions; path filters usage sites, \
                          not candidate definitions. include_definitions also lists definitions.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "Identifier to look up, e.g. start or Server::start" },
                    "path": { "type": "string", "description": "Limit to this file or directory" },
                    "include_definitions": { "type": "boolean", "default": false },
                    "max_results": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": MAX_RESULTS,
                        "default": DEFAULT_RESULTS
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
        let Some(&name) = parts.last() else {
            return Err(ToolError::InvalidArgs("name must not be empty".to_string()));
        };
        let scope = scope_arg(&self.ctx, args.path.as_deref())?;
        let with_defs = args.include_definitions.unwrap_or(false);
        let limit = clamp_or(args.max_results, DEFAULT_RESULTS, 1, MAX_RESULTS);

        let index = self.ctx.index.current();
        let (mut indexed_total, mut indexed_files) = (0, 0);
        let mut rels = Vec::new();
        for file in index.files.iter().filter(|f| in_scope(&f.rel, &scope)) {
            let count = file.ref_count(name) as usize;
            if count > 0 {
                indexed_total += count;
                indexed_files += 1;
            }
            let defines = with_defs
                && file
                    .defs
                    .iter()
                    .any(|def| qualified_matches(&def.qualified, &parts));
            if count > 0 || defines {
                rels.push(file.rel.clone());
            }
        }

        let (mut defs_out, mut defs_found) = (String::new(), 0);
        let (mut refs_out, mut shown, mut shown_files) = (String::new(), 0, 0);
        for rel in &rels {
            let Ok(file) = load_file(&self.ctx, rel) else {
                continue;
            };
            if with_defs {
                for def in file
                    .parsed
                    .defs
                    .iter()
                    .filter(|def| qualified_matches(&def.qualified, &parts))
                {
                    if defs_found < limit {
                        defs_out.push_str(&format!(
                            "{}:{} {} {}\n",
                            file.rel,
                            line_label(&def.span),
                            def.kind.name(),
                            def.qualified
                        ));
                    }
                    defs_found += 1;
                }
            }
            if shown < limit {
                let before = shown;
                push_refs(&mut refs_out, &file, name, limit, &mut shown);
                if shown > before {
                    shown_files += 1;
                }
            } else if !with_defs {
                break;
            }
        }

        let mut out = String::new();
        push_matching_notes(&mut out, &index, &parts);
        if with_defs {
            if defs_found == 0 {
                out.push_str(&format!(
                    "No definitions of '{}' found.\n",
                    args.name.trim()
                ));
            } else {
                out.push_str(&format!("Definitions of '{}':\n", args.name.trim()));
                out.push_str(&defs_out);
            }
        }
        if shown == 0 {
            let place = if scope.is_empty() {
                String::new()
            } else {
                format!(" under '{scope}'")
            };
            out.push_str(&format!("No references to '{name}' found{place}.\n"));
        } else if shown == limit && indexed_total > shown {
            out.push_str(&format!(
                "References to '{name}': showing {shown} of {indexed_total} in {}\n",
                counted(indexed_files, "file")
            ));
            out.push_str(&refs_out);
            out.push_str("(narrow with path or raise max_results to see more)\n");
        } else {
            out.push_str(&format!(
                "References to '{name}': {shown} in {}\n",
                counted(shown_files, "file")
            ));
            out.push_str(&refs_out);
        }
        Ok(out)
    }
}

fn push_matching_notes(out: &mut String, index: &Index, parts: &[&str]) {
    let name = parts[parts.len() - 1];
    if parts.len() > 1 {
        out.push_str(&format!(
            "Note: '{}' is searched as identifier '{name}'; receiver types and lexical bindings \
             are not resolved. Qualification only filters listed definitions.\n",
            parts.join("::")
        ));
    }
    let candidates: Vec<_> = index
        .defs_named(name)
        .iter()
        .copied()
        .filter(|&id| index.def(id).kind.defines_name())
        .collect();
    if candidates.len() > 1 {
        out.push_str(&format!(
            "Ambiguous identifier '{name}': {} indexed definitions across the workspace. \
             Usages are name matches, not resolved bindings.\n",
            candidates.len()
        ));
        for &id in candidates.iter().take(MAX_CANDIDATES) {
            let def = index.def(id);
            out.push_str(&format!(
                "  {}:{} {} {}\n",
                index.files[id.file].rel,
                line_label(&def.span),
                def.kind.name(),
                def.qualified
            ));
        }
        if candidates.len() > MAX_CANDIDATES {
            out.push_str(&format!(
                "  ({} more definitions; use search_symbols with path to inspect)\n",
                candidates.len() - MAX_CANDIDATES
            ));
        }
    }
    if index.truncated || index.skipped_large > 0 {
        out.push_str(
            "Note: the index is incomplete; additional definitions or usages may exist.\n",
        );
    }
}

/// Appends the sites of `name` in `file` until `shown` reaches `limit`.
fn push_refs(out: &mut String, file: &LoadedFile, name: &str, limit: usize, shown: &mut usize) {
    let lines: Vec<&str> = file.source.lines().collect();
    for site in file.parsed.refs.iter().filter(|r| r.name == name) {
        if *shown >= limit {
            return;
        }
        let kind = match site.kind {
            RefKind::Call => "call",
            RefKind::Type => "type",
            RefKind::Name => "ref",
        };
        let context = match enclosing(&file.parsed.defs, site.line) {
            Some(def) => format!(" in {}", def.qualified),
            None => String::new(),
        };
        let text = lines
            .get(site.line - 1)
            .map_or(String::new(), |l| snippet(l));
        out.push_str(&format!(
            "{}:{}:{} {kind}{context}: {text}\n",
            file.rel, site.line, site.column
        ));
        *shown += 1;
    }
}

/// The innermost definition whose lines contain `line`.
fn enclosing(defs: &[Def], line: usize) -> Option<&Def> {
    defs.iter()
        .filter(|def| def.span.start_line <= line && line <= def.span.end_line)
        .max_by_key(|def| def.depth)
}

fn counted(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("{n} {noun}")
    } else {
        format!("{n} {noun}s")
    }
}
