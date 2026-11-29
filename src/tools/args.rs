//! Helpers shared by tool implementations for argument handling.

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::registry::ToolError;

/// Deserializes tool arguments; `null` counts as `{}`.
///
/// Argument structs should use `#[serde(deny_unknown_fields)]` so typos are reported.
pub fn parse_args<T: DeserializeOwned>(args: Value) -> Result<T, ToolError> {
    let args = if args.is_null() {
        Value::Object(Map::new())
    } else {
        args
    };
    serde_json::from_value(args).map_err(|e| ToolError::InvalidArgs(e.to_string()))
}

/// Returns `value` (or `default` when absent) clamped into `min..=max`.
pub fn clamp_or(value: Option<usize>, default: usize, min: usize, max: usize) -> usize {
    value.unwrap_or(default).clamp(min, max)
}
