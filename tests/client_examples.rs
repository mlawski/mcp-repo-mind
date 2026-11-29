//! The client configuration examples parse and start our binary.

use serde_json::{Value, json};

const BINARY: &str = "mcp-repo-mind";

fn parse(name: &str, text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{name} is not valid JSON: {e}"))
}

fn args_of(entry: &Value) -> Vec<&str> {
    entry["args"]
        .as_array()
        .expect("args array")
        .iter()
        .map(|a| a.as_str().expect("string arg"))
        .collect()
}

fn assert_absolute_root(entry: &Value) {
    let args = args_of(entry);
    assert_eq!(args.len(), 2);
    assert_eq!(args[0], "--root");
    assert!(
        args[1].starts_with('/'),
        "root must be absolute: {}",
        args[1]
    );
}

#[test]
fn copilot_example_runs_the_binary_over_stdio() {
    let config = parse(
        "copilot.mcp.json",
        include_str!("../examples/clients/copilot.mcp.json"),
    );
    let entry = &config["mcpServers"]["repo-mind"];
    assert_eq!(entry["type"], "stdio");
    assert_eq!(entry["command"], BINARY);
    assert!(args_of(entry).is_empty());
    assert_eq!(entry["tools"], json!(["*"]));
}

#[test]
fn zed_example_passes_an_explicit_root() {
    let config = parse(
        "zed.settings.json",
        include_str!("../examples/clients/zed.settings.json"),
    );
    let entry = &config["context_servers"]["repo-mind"];
    assert_eq!(entry["command"], BINARY);
    assert_absolute_root(entry);
    assert!(entry["env"].is_object());
}

#[test]
fn opencode_example_uses_a_command_array() {
    let config = parse(
        "opencode.json",
        include_str!("../examples/clients/opencode.json"),
    );
    assert_eq!(config["$schema"], "https://opencode.ai/config.json");
    let entry = &config["mcp"]["servers"]["repo-mind"];
    assert_eq!(entry["type"], "local");
    assert_eq!(entry["command"], json!([BINARY]));
    assert_eq!(entry["protocol"], "auto");
}

#[test]
fn claude_code_example_roots_at_the_project_dir() {
    let config = parse(
        "claude-code.mcp.json",
        include_str!("../examples/clients/claude-code.mcp.json"),
    );
    let entry = &config["mcpServers"]["repo-mind"];
    assert_eq!(entry["type"], "stdio");
    assert_eq!(entry["command"], BINARY);
    assert_eq!(args_of(entry), ["--root", "${CLAUDE_PROJECT_DIR:-.}"]);
}

#[test]
fn claude_desktop_example_passes_an_explicit_root() {
    let config = parse(
        "claude-desktop.json",
        include_str!("../examples/clients/claude-desktop.json"),
    );
    let entry = &config["mcpServers"]["repo-mind"];
    assert_eq!(entry["command"], BINARY);
    assert_absolute_root(entry);
}
