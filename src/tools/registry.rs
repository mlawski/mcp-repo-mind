//! The `Tool` trait and the registry that serves `tools/list` and `tools/call`.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::error::{AppError, Result};

/// Side-effect profile of a tool; drives MCP tool annotations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behavior {
    ReadOnly,
    Mutating { destructive: bool, idempotent: bool },
}

/// Static description of a tool.
#[derive(Clone, Debug)]
pub struct ToolSpec {
    pub name: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// JSON Schema for the `arguments` object; must have `"type": "object"`.
    pub input_schema: Value,
    pub behavior: Behavior,
}

impl ToolSpec {
    /// The tool definition as listed in `tools/list`.
    pub fn definition(&self) -> Value {
        let annotations = match self.behavior {
            Behavior::ReadOnly => json!({
                "title": self.title,
                "readOnlyHint": true,
                "openWorldHint": false,
            }),
            Behavior::Mutating {
                destructive,
                idempotent,
            } => json!({
                "title": self.title,
                "readOnlyHint": false,
                "destructiveHint": destructive,
                "idempotentHint": idempotent,
                "openWorldHint": false,
            }),
        };
        json!({
            "name": self.name,
            "title": self.title,
            "description": self.description,
            "inputSchema": self.input_schema,
            "annotations": annotations,
        })
    }
}

/// Failure of a tool call; reported to the client as an `isError` result.
#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    #[error("Invalid arguments: {0}")]
    InvalidArgs(String),
    #[error("{0}")]
    Failed(String),
}

impl From<AppError> for ToolError {
    fn from(error: AppError) -> Self {
        match error {
            AppError::InvalidInput(message) => ToolError::InvalidArgs(message),
            other => ToolError::Failed(other.to_string()),
        }
    }
}

/// An MCP tool. `call` runs on a blocking thread, so it may do synchronous I/O.
pub trait Tool: Send + Sync + 'static {
    fn spec(&self) -> ToolSpec;
    fn call(&self, args: Value) -> std::result::Result<String, ToolError>;
}

struct Entry {
    name: &'static str,
    tool: Arc<dyn Tool>,
    definition: Value,
}

/// All tools, in registration order.
#[derive(Default)]
pub struct ToolRegistry {
    entries: Vec<Entry>,
    by_name: HashMap<&'static str, usize>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a tool after validating its name and input schema.
    pub fn register<T: Tool>(&mut self, tool: T) -> Result<()> {
        let spec = tool.spec();
        validate_name(spec.name)?;
        if self.by_name.contains_key(spec.name) {
            return Err(AppError::invalid(format!(
                "tool '{}' is registered twice",
                spec.name
            )));
        }
        if spec.input_schema.get("type").and_then(Value::as_str) != Some("object") {
            return Err(AppError::invalid(format!(
                "input schema of tool '{}' must have \"type\": \"object\"",
                spec.name
            )));
        }
        self.by_name.insert(spec.name, self.entries.len());
        self.entries.push(Entry {
            name: spec.name,
            tool: Arc::new(tool),
            definition: spec.definition(),
        });
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<Arc<dyn Tool>> {
        let index = *self.by_name.get(name)?;
        Some(Arc::clone(&self.entries[index].tool))
    }

    pub fn definitions(&self) -> Vec<Value> {
        self.entries
            .iter()
            .map(|entry| entry.definition.clone())
            .collect()
    }

    pub fn names(&self) -> Vec<&'static str> {
        self.entries.iter().map(|entry| entry.name).collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn validate_name(name: &str) -> Result<()> {
    let valid = !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'));
    if valid {
        Ok(())
    } else {
        Err(AppError::invalid(format!(
            "invalid tool name '{name}' (use 1-64 chars of A-Z a-z 0-9 _ - .)"
        )))
    }
}
