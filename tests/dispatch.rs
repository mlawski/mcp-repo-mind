use std::sync::Arc;

use mcp_repo_mind::mcp::dispatch::{Action, Dispatcher};
use mcp_repo_mind::mcp::jsonrpc::Id;
use mcp_repo_mind::mcp::version::Era;
use mcp_repo_mind::tools::args::parse_args;
use mcp_repo_mind::tools::{Behavior, Tool, ToolError, ToolRegistry, ToolSpec};
use serde::Deserialize;
use serde_json::{Value, json};

struct Echo;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EchoArgs {
    text: String,
}

impl Tool for Echo {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "echo",
            title: "Echo",
            description: "Returns the given text",
            input_schema: json!({
                "type": "object",
                "properties": { "text": { "type": "string" } },
                "required": ["text"],
                "additionalProperties": false
            }),
            behavior: Behavior::ReadOnly,
        }
    }

    fn call(&self, args: Value) -> Result<String, ToolError> {
        let args: EchoArgs = parse_args(args)?;
        Ok(args.text)
    }
}

const MODERN_META: &str = r#""_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}"#;

fn dispatcher() -> Dispatcher {
    let mut registry = ToolRegistry::new();
    registry.register(Echo).unwrap();
    Dispatcher::new(Arc::new(registry))
}

fn reply(action: Action) -> Value {
    match action {
        Action::Reply(value) => value,
        _ => panic!("expected an immediate reply"),
    }
}

fn initialize(d: &mut Dispatcher, version: &str) -> Value {
    let line = format!(
        r#"{{"jsonrpc":"2.0","id":0,"method":"initialize","params":{{"protocolVersion":"{version}","capabilities":{{}},"clientInfo":{{"name":"t","version":"1"}}}}}}"#
    );
    reply(d.handle_line(&line))
}

#[test]
fn legacy_handshake_negotiates_version() {
    let mut d = dispatcher();
    let response = initialize(&mut d, "2025-06-18");
    assert_eq!(response["id"], 0);
    assert_eq!(response["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(response["result"]["serverInfo"]["name"], "mcp-repo-mind");
    assert_eq!(
        response["result"]["capabilities"]["tools"]["listChanged"],
        false
    );
    assert_eq!(d.negotiated_version(), Some("2025-06-18"));
    let again = initialize(&mut d, "2025-06-18");
    assert_eq!(again["error"]["code"], -32600);
}

#[test]
fn unknown_legacy_version_falls_back_to_latest() {
    let mut d = dispatcher();
    let response = initialize(&mut d, "1999-01-01");
    assert_eq!(response["result"]["protocolVersion"], "2025-11-25");
}

#[test]
fn legacy_requires_initialize_except_ping() {
    let mut d = dispatcher();
    let ping = reply(d.handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#));
    assert_eq!(ping["result"], json!({}));
    let list = reply(d.handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#));
    assert_eq!(list["error"]["code"], -32600);
}

#[test]
fn legacy_tools_list_has_plain_result() {
    let mut d = dispatcher();
    initialize(&mut d, "2025-11-25");
    let list = reply(d.handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#));
    let tools = list["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0]["name"], "echo");
    assert_eq!(tools[0]["annotations"]["readOnlyHint"], true);
    assert!(list["result"].get("resultType").is_none());
    assert!(list["result"].get("ttlMs").is_none());
}

#[test]
fn tools_call_yields_call_action() {
    let mut d = dispatcher();
    initialize(&mut d, "2025-11-25");
    let line = r#"{"jsonrpc":"2.0","id":"c1","method":"tools/call","params":{"name":"echo","arguments":{"text":"hi"}}}"#;
    match d.handle_line(line) {
        Action::CallTool {
            id,
            era,
            tool,
            args,
        } => {
            assert_eq!(id, Id::Str("c1".into()));
            assert_eq!(era, Era::Legacy);
            assert_eq!(tool.call(args).unwrap(), "hi");
        }
        _ => panic!("expected CallTool"),
    }
}

#[test]
fn tools_call_validates_name_and_arguments() {
    let mut d = dispatcher();
    initialize(&mut d, "2025-11-25");
    let unknown = reply(
        d.handle_line(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"nope"}}"#),
    );
    assert_eq!(unknown["error"]["code"], -32602);
    assert_eq!(unknown["error"]["message"], "Unknown tool: nope");
    let bad_args = reply(d.handle_line(
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"echo","arguments":[1]}}"#,
    ));
    assert_eq!(bad_args["error"]["code"], -32602);
}

#[test]
fn modern_requests_are_stateless_and_decorated() {
    let mut d = dispatcher();
    let line =
        format!(r#"{{"jsonrpc":"2.0","id":5,"method":"tools/list","params":{{{MODERN_META}}}}}"#);
    let list = reply(d.handle_line(&line));
    let result = &list["result"];
    assert_eq!(result["tools"][0]["name"], "echo");
    assert_eq!(result["resultType"], "complete");
    assert_eq!(result["ttlMs"], 3_600_000);
    assert_eq!(result["cacheScope"], "public");
    assert_eq!(
        result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "mcp-repo-mind"
    );
}

#[test]
fn server_discover_needs_modern_meta() {
    let mut d = dispatcher();
    let line = format!(
        r#"{{"jsonrpc":"2.0","id":6,"method":"server/discover","params":{{{MODERN_META}}}}}"#
    );
    let discover = reply(d.handle_line(&line));
    assert_eq!(discover["result"]["supportedVersions"][0], "2026-07-28");
    assert_eq!(
        discover["result"]["capabilities"]["tools"]["listChanged"],
        false
    );
    let legacy = reply(d.handle_line(r#"{"jsonrpc":"2.0","id":7,"method":"server/discover"}"#));
    assert_eq!(legacy["error"]["code"], -32602);
    let modern_init =
        format!(r#"{{"jsonrpc":"2.0","id":8,"method":"initialize","params":{{{MODERN_META}}}}}"#);
    assert_eq!(reply(d.handle_line(&modern_init))["error"]["code"], -32601);
}

#[test]
fn unsupported_modern_version_is_rejected() {
    let mut d = dispatcher();
    let line = r#"{"jsonrpc":"2.0","id":9,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2099-01-01","io.modelcontextprotocol/clientCapabilities":{}}}}"#;
    let response = reply(d.handle_line(line));
    assert_eq!(response["id"], 9);
    assert_eq!(response["error"]["code"], -32022);
}

#[test]
fn notifications_responses_and_garbage() {
    let mut d = dispatcher();
    let cancel = r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":5}}"#;
    assert!(matches!(d.handle_line(cancel), Action::Cancel(Id::Num(5))));
    let initialized = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
    assert!(matches!(d.handle_line(initialized), Action::Nothing));
    let response = r#"{"jsonrpc":"2.0","id":1,"result":{}}"#;
    assert!(matches!(d.handle_line(response), Action::Nothing));
    let garbage = reply(d.handle_line("not json"));
    assert_eq!(garbage["id"], Value::Null);
    assert_eq!(garbage["error"]["code"], -32700);
    initialize(&mut d, "2025-11-25");
    let unknown = reply(d.handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"resources/list"}"#));
    assert_eq!(unknown["error"]["code"], -32601);
}
