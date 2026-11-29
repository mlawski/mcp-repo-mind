//! `get_file_skeleton`: structural outline of one file.

use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Value, json};

use super::args::parse_args;
use super::registry::{Behavior, Tool, ToolError, ToolSpec};
use super::shared::load_file;
use crate::context::AppContext;
use crate::render::render_skeleton;

pub struct FileSkeletonTool {
    ctx: Arc<AppContext>,
}

impl FileSkeletonTool {
    pub fn new(ctx: Arc<AppContext>) -> Self {
        FileSkeletonTool { ctx }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Args {
    path: String,
}

impl Tool for FileSkeletonTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "get_file_skeleton",
            title: "File skeleton",
            description: "Outline of one source file: signatures of types, traits, classes, \
                          functions and methods with line numbers; bodies collapsed to { ... }. \
                          Read this before read_symbol_source.",
            input_schema: json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "File path relative to the repository root" }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
            behavior: Behavior::ReadOnly,
        }
    }

    fn call(&self, args: Value) -> Result<String, ToolError> {
        let args: Args = parse_args(args)?;
        let file = load_file(&self.ctx, &args.path)?;
        Ok(render_skeleton(
            &file.rel,
            file.lang,
            &file.source,
            &file.parsed,
        ))
    }
}
