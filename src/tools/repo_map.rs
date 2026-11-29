//! `get_repo_map`: PageRank-weighted overview of the repository.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use super::args::{clamp_or, parse_args};
use super::registry::{Behavior, Tool, ToolError, ToolSpec};
use super::shared::scope_arg;
use crate::context::AppContext;
use crate::render::{DEFAULT_MAP_TOKENS, render_repo_map};

pub const MIN_MAP_TOKENS: usize = 256;
pub const MAX_MAP_TOKENS: usize = 16_384;

pub struct RepoMapTool {
    ctx: Arc<AppContext>,
}

impl RepoMapTool {
    pub fn new(ctx: Arc<AppContext>) -> Self {
        RepoMapTool { ctx }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    path: Option<String>,
    max_tokens: Option<usize>,
}

impl Tool for RepoMapTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "get_repo_map",
            title: "Repository map",
            description: "Compressed map of the most important definitions, ranked by PageRank \
                          over cross-file references, grouped by file with line numbers. \
                          Start here to orient in an unfamiliar repository.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Limit to this directory or file (relative to the repository root)" },
                    "max_tokens": {
                        "type": "integer",
                        "minimum": MIN_MAP_TOKENS,
                        "maximum": MAX_MAP_TOKENS,
                        "default": DEFAULT_MAP_TOKENS,
                        "description": "Output budget in tokens"
                    }
                },
                "additionalProperties": false
            }),
            behavior: Behavior::ReadOnly,
        }
    }

    fn call(&self, args: Value) -> Result<String, ToolError> {
        let args: Args = parse_args(args)?;
        let scope = scope_arg(&self.ctx, args.path.as_deref())?;
        let budget = clamp_or(
            args.max_tokens,
            DEFAULT_MAP_TOKENS,
            MIN_MAP_TOKENS,
            MAX_MAP_TOKENS,
        );
        let index = self.ctx.index.current();
        let ranking = self.ctx.ranks.get(&index, &scope);
        let mut out = render_repo_map(&index, &ranking, &scope, budget);
        if index.truncated {
            out.push_str(&format!(
                "Note: the file limit was reached after {} files; narrow `path` to see the rest.\n",
                index.files.len()
            ));
        }
        if index.skipped_large > 0 {
            out.push_str(&format!(
                "Note: {} files larger than 1 MiB were not indexed.\n",
                index.skipped_large
            ));
        }
        Ok(out)
    }
}
