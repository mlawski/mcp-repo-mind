//! Bounded literal search across repository text, independent of language support.

use std::fs::File;
use std::io::Read;
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use super::args::{clamp_or, parse_args};
use super::registry::{Behavior, Tool, ToolError, ToolSpec};
use super::shared::{MAX_SNIPPET_CHARS, scope_arg};
use crate::context::AppContext;
use crate::index::in_scope;
use crate::log_warn;
use crate::workspace::WalkOptions;
use crate::workspace::walk::entries;

pub const DEFAULT_RESULTS: usize = 50;
pub const MAX_RESULTS: usize = 500;
pub const MAX_TOTAL_BYTES: u64 = 64 * 1024 * 1024;

pub struct TextSearchTool {
    ctx: Arc<AppContext>,
}

impl TextSearchTool {
    pub fn new(ctx: Arc<AppContext>) -> Self {
        Self { ctx }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    query: String,
    path: Option<String>,
    case_sensitive: Option<bool>,
    max_results: Option<usize>,
}

impl Tool for TextSearchTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "search_text",
            title: "Search repository text",
            description: "Literal, single-line search in UTF-8 repository files, including docs \
                          and configs. Returns one path:line:byte-column snippet per matching \
                          line. Honors repository ignore rules; skips hidden, binary and large \
                          files. Reports truncation and skipped files. No regular expressions.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Nonempty literal text; no newlines" },
                    "path": { "type": "string", "description": "Limit to this file or directory" },
                    "case_sensitive": {
                        "type": "boolean",
                        "default": true,
                        "description": "Set false for ASCII-insensitive matching; non-ASCII text stays exact"
                    },
                    "max_results": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": MAX_RESULTS,
                        "default": DEFAULT_RESULTS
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
        if args.query.is_empty() || args.query.contains(['\n', '\r', '\0']) {
            return Err(ToolError::InvalidArgs(
                "query must be nonempty literal text without newlines or NUL bytes".into(),
            ));
        }
        let scope = scope_arg(&self.ctx, args.path.as_deref())?;
        self.search(args, &scope, WalkOptions::default(), MAX_TOTAL_BYTES)
    }
}

impl TextSearchTool {
    fn search(
        &self,
        args: Args,
        scope: &str,
        options: WalkOptions,
        max_bytes: u64,
    ) -> Result<String, ToolError> {
        let case_sensitive = args.case_sensitive.unwrap_or(true);
        let needle = if case_sensitive {
            args.query.clone()
        } else {
            args.query.to_ascii_lowercase()
        };
        let limit = clamp_or(args.max_results, DEFAULT_RESULTS, 1, MAX_RESULTS);
        let mut results = String::new();
        let (mut shown, mut files, mut bytes) = (0, 0, 0);
        let (mut large, mut nontext, mut errors) = (0, 0, 0);
        let mut incomplete = None;
        'files: for entry in entries(&self.ctx.workspace) {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    log_warn!("text search skipping unreadable entry: {error}");
                    errors += 1;
                    continue;
                }
            };
            if !entry.file_type().is_some_and(|kind| kind.is_file()) {
                continue;
            }
            let Some(rel) = self.ctx.workspace.relative(entry.path()) else {
                continue;
            };
            if !in_scope(&rel, scope) {
                continue;
            }
            if files >= options.max_files {
                incomplete = Some("file scan limit reached");
                break;
            }
            files += 1;
            let remaining = max_bytes - bytes;
            let read_limit = (options.max_file_bytes + 1).min(remaining + 1);
            let mut data = Vec::new();
            let path = self.ctx.workspace.resolve(&rel)?;
            let read =
                File::open(path).and_then(|file| file.take(read_limit).read_to_end(&mut data));
            if data.len() as u64 > remaining {
                incomplete = Some("byte scan limit reached");
                break;
            }
            bytes += data.len() as u64;
            if let Err(error) = read {
                log_warn!("text search skipping {rel}: {error}");
                errors += 1;
                continue;
            }
            if data.len() as u64 > options.max_file_bytes {
                large += 1;
                continue;
            }
            let text = match std::str::from_utf8(&data) {
                Ok(text) if !data.contains(&0) => text,
                _ => {
                    nontext += 1;
                    continue;
                }
            };
            for (line_number, line) in text.lines().enumerate() {
                let column = if case_sensitive {
                    line.find(&needle)
                } else {
                    line.to_ascii_lowercase().find(&needle)
                };
                let Some(column) = column else {
                    continue;
                };
                if shown >= limit {
                    incomplete = Some("result limit reached");
                    break 'files;
                }
                results.push_str(&format!(
                    "{rel}:{}:{}: {}\n",
                    line_number + 1,
                    column + 1,
                    matching_snippet(line, column)
                ));
                shown += 1;
            }
        }
        let mut out = format!("Text search: {shown} matching line(s); {files} file(s) examined.\n");
        out.push_str(&results);
        if let Some(reason) = incomplete {
            out.push_str(&format!("Search incomplete: {reason}; narrow with path"));
            if reason == "result limit reached" {
                out.push_str(" or raise max_results");
            }
            out.push_str(".\n");
        }
        if large + nontext + errors > 0 {
            out.push_str(&format!(
                "Skipped: {large} oversized, {nontext} binary/non-UTF-8, {errors} unreadable file(s)/entries.\n"
            ));
        }
        Ok(out)
    }
}

fn matching_snippet(line: &str, column: usize) -> String {
    let start = line[..column]
        .char_indices()
        .rev()
        .nth(39)
        .map_or(0, |(offset, _)| offset);
    let tail = &line[start..];
    let end = tail
        .char_indices()
        .nth(MAX_SNIPPET_CHARS)
        .map_or(tail.len(), |(offset, _)| offset);
    format!(
        "{}{}{}",
        if start > 0 { "..." } else { "" },
        &tail[..end],
        if end < tail.len() { "..." } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Config;
    use crate::log::Level;

    fn search_with_limits(contents: &[(&str, &str)], options: WalkOptions, bytes: u64) -> String {
        let dir = tempfile::tempdir().unwrap();
        for &(name, text) in contents {
            std::fs::write(dir.path().join(name), text).unwrap();
        }
        let ctx = Arc::new(
            AppContext::new(Config {
                root: dir.path().to_path_buf(),
                db_path: None,
                log_level: Level::Warn,
            })
            .unwrap(),
        );
        TextSearchTool::new(ctx)
            .search(
                Args {
                    query: "hit".into(),
                    path: None,
                    case_sensitive: None,
                    max_results: None,
                },
                "",
                options,
                bytes,
            )
            .unwrap()
    }

    #[test]
    fn file_budget_reports_incomplete_without_searching_extra_files() {
        let out = search_with_limits(
            &[("a.txt", "hit"), ("b.txt", "hit"), ("c.txt", "hit")],
            WalkOptions {
                max_files: 2,
                max_file_bytes: 10,
            },
            100,
        );
        assert!(
            out.contains("2 matching line(s); 2 file(s) examined"),
            "{out}"
        );
        assert!(out.contains("file scan limit reached"), "{out}");
        assert!(!out.contains("c.txt:"), "{out}");
    }

    #[test]
    fn byte_budget_accepts_exact_limit_and_reports_remaining_files() {
        let options = WalkOptions {
            max_files: 10,
            max_file_bytes: 10,
        };
        let exact = search_with_limits(&[("a.txt", "hit"), ("b.txt", "hit")], options, 6);
        assert!(exact.contains("2 matching line(s)"), "{exact}");
        assert!(!exact.contains("incomplete"), "{exact}");
        let out = search_with_limits(
            &[("a.txt", "hit"), ("b.txt", "hit"), ("c.txt", "hit")],
            options,
            6,
        );
        assert!(out.contains("2 matching line(s)"), "{out}");
        assert!(out.contains("byte scan limit reached"), "{out}");
        assert!(!out.contains("c.txt:"), "{out}");
    }

    #[test]
    fn per_file_limit_includes_exact_size_and_skips_one_byte_over() {
        let out = search_with_limits(
            &[("a.txt", "hit"), ("b.txt", "hit!")],
            WalkOptions {
                max_files: 10,
                max_file_bytes: 3,
            },
            100,
        );
        assert!(out.contains("a.txt:1:1: hit"), "{out}");
        assert!(!out.contains("b.txt:"), "{out}");
        assert!(out.contains("Skipped: 1 oversized"), "{out}");
    }
}
