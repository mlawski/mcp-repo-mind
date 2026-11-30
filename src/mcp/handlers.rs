//! Pure builders for MCP result payloads.

use serde_json::{Map, Value, json};

use super::version::{self, Era, META_SERVER_INFO};
use crate::tools::{ToolError, ToolRegistry};

pub const SERVER_NAME: &str = "mcp-repo-mind";
pub const SERVER_TITLE: &str = "Repo Mind";
/// How long clients may cache `tools/list` and `server/discover` (modern era).
pub const LIST_TTL_MS: u64 = 3_600_000;

pub const INSTRUCTIONS: &str = "\
Repo Mind indexes this repository with Tree-sitter and keeps persistent project learnings.
Suggested workflow:
1. manage_learnings action=query: recall earlier decisions, bugs and conventions before editing.
2. get_repo_map: ranked overview of the most important files and symbols.
3. get_file_skeleton: outline of one file with line numbers, bodies collapsed.
4. read_symbol_source: exact source of one function/class/type instead of whole files.
5. find_references / search_symbols / search_text: navigate usages, symbols and literal text.
6. get_git_context: uncommitted changes or recent commits.
7. manage_learnings action=store: record new decisions, gotchas and fixed bugs.";

pub fn server_info() -> Value {
    json!({
        "name": SERVER_NAME,
        "title": SERVER_TITLE,
        "version": env!("CARGO_PKG_VERSION"),
    })
}

pub fn capabilities() -> Value {
    json!({ "tools": { "listChanged": false } })
}

/// Result of the legacy `initialize` request.
pub fn initialize_result(protocol_version: &str) -> Value {
    json!({
        "protocolVersion": protocol_version,
        "capabilities": capabilities(),
        "serverInfo": server_info(),
        "instructions": INSTRUCTIONS,
    })
}

/// Result of the modern `server/discover` request.
pub fn discover_result() -> Value {
    json!({
        "supportedVersions": version::all_supported_versions(),
        "capabilities": capabilities(),
        "instructions": INSTRUCTIONS,
        "ttlMs": LIST_TTL_MS,
        "cacheScope": "public",
    })
}

pub fn tools_list_result(registry: &ToolRegistry, era: Era) -> Value {
    let mut result = json!({ "tools": registry.definitions() });
    if era == Era::Modern {
        result["ttlMs"] = json!(LIST_TTL_MS);
        result["cacheScope"] = json!("public");
    }
    result
}

/// Converts a tool outcome into a `CallToolResult`.
pub fn tool_call_result(outcome: Result<String, ToolError>) -> Value {
    let (text, is_error) = match outcome {
        Ok(text) => (text, false),
        Err(error) => (error.to_string(), true),
    };
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error,
    })
}

/// Adds the fields the modern (2026-07-28+) protocol requires on every result.
pub fn finish(era: Era, mut result: Value) -> Value {
    if era == Era::Modern
        && let Value::Object(map) = &mut result
    {
        map.insert("resultType".into(), json!("complete"));
        let meta = map
            .entry("_meta")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Value::Object(meta) = meta {
            meta.insert(META_SERVER_INFO.into(), server_info());
        }
    }
    result
}
