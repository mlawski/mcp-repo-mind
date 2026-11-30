//! End to end: the real binary over stdin/stdout, as an MCP client runs it.

mod git_fixture;

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;

use git_fixture::{commit_all, git_available, init_repo, write};
use serde_json::{Value, json};
use tempfile::TempDir;

const LIB: &str =
    "pub fn helper() -> u32 {\n    1\n}\n\npub fn entry() -> u32 {\n    helper() + 1\n}\n";

const TOOLS: [&str; 8] = [
    "get_repo_map",
    "get_file_skeleton",
    "read_symbol_source",
    "find_references",
    "get_git_context",
    "search_symbols",
    "search_text",
    "manage_learnings",
];

const RESPONSE_TIMEOUT: Duration = Duration::from_secs(30);

struct Server {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
}

impl Server {
    fn start(root: &Path) -> Server {
        let mut child = Command::new(env!("CARGO_BIN_EXE_mcp-repo-mind"))
            .arg("--root")
            .arg(root)
            .args(["--log-level", "error"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("server starts");
        let stdin = child.stdin.take();
        let stdout = child.stdout.take().expect("piped stdout");
        let (sender, lines) = channel();
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Server {
            child,
            stdin,
            lines,
        }
    }

    fn send(&mut self, message: Value) {
        let stdin = self.stdin.as_mut().expect("stdin is open");
        writeln!(stdin, "{message}").expect("write request");
        stdin.flush().expect("flush request");
    }

    /// Sends a request and returns the response with the same id.
    fn request(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let line = self
                .lines
                .recv_timeout(RESPONSE_TIMEOUT)
                .unwrap_or_else(|e| panic!("no response to request {id}: {e}"));
            let message: Value = serde_json::from_str(&line)
                .unwrap_or_else(|e| panic!("stdout line is not JSON ({e}): {line}"));
            assert_eq!(message["jsonrpc"], "2.0", "{message}");
            if message["id"] == id {
                return message;
            }
        }
    }

    /// Calls a tool and returns its text and `isError` flag.
    fn call(
        &mut self,
        id: i64,
        tool: &str,
        arguments: Value,
        meta: Option<&Value>,
    ) -> (String, bool) {
        let mut params = json!({ "name": tool, "arguments": arguments });
        if let Some(meta) = meta {
            params["_meta"] = meta.clone();
        }
        let response = self.request(id, "tools/call", params);
        let result = &response["result"];
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("no text content: {response}"));
        let is_error = result["isError"]
            .as_bool()
            .unwrap_or_else(|| panic!("no isError flag: {response}"));
        (text.to_string(), is_error)
    }

    /// Closes stdin and expects a clean exit.
    fn stop(mut self) {
        drop(self.stdin.take());
        let status = self.child.wait().expect("server exits");
        assert!(status.success(), "{status}");
    }
}

/// A small Rust project; committed when git is installed.
fn project() -> (TempDir, bool) {
    let has_git = git_available();
    let dir = if has_git {
        init_repo()
    } else {
        tempfile::tempdir().unwrap()
    };
    write(
        dir.path(),
        &[
            ("src/lib.rs", LIB),
            ("app.py", "def run():\n    return 1\n"),
        ],
    );
    if has_git {
        commit_all(dir.path(), "initial");
    }
    (dir, has_git)
}

fn modern_meta() -> Value {
    json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {}
    })
}

#[test]
fn legacy_session_lists_and_calls_every_tool() {
    let (dir, has_git) = project();
    let mut server = Server::start(dir.path());

    let init = server.request(
        1,
        "initialize",
        json!({
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "e2e", "version": "0" }
        }),
    );
    let result = &init["result"];
    assert_eq!(result["protocolVersion"], "2025-11-25", "{init}");
    assert_eq!(result["serverInfo"]["name"], "mcp-repo-mind");
    assert!(
        result["instructions"]
            .as_str()
            .unwrap()
            .contains("manage_learnings")
    );
    server.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));

    let list = server.request(2, "tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().expect("tools array");
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(names, TOOLS);
    for tool in tools {
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert!(!tool["description"].as_str().unwrap().is_empty(), "{tool}");
    }
    let read_only: Vec<bool> = tools
        .iter()
        .map(|t| t["annotations"]["readOnlyHint"] == true)
        .collect();
    assert_eq!(read_only, [true, true, true, true, true, true, true, false]);

    let (map, error) = server.call(3, "get_repo_map", json!({}), None);
    assert!(!error && map.contains("src/lib.rs"), "{map}");
    let (skeleton, error) = server.call(
        4,
        "get_file_skeleton",
        json!({ "path": "src/lib.rs" }),
        None,
    );
    assert!(
        !error && skeleton.contains("pub fn entry() -> u32"),
        "{skeleton}"
    );
    let (source, error) = server.call(5, "read_symbol_source", json!({ "name": "helper" }), None);
    assert!(
        !error && source.contains("pub fn helper() -> u32"),
        "{source}"
    );
    let (refs, error) = server.call(6, "find_references", json!({ "name": "helper" }), None);
    assert!(
        !error && refs.contains("src/lib.rs:6:5 call in entry: helper() + 1"),
        "{refs}"
    );
    let (changes, error) = server.call(7, "get_git_context", json!({}), None);
    if has_git {
        assert_eq!(
            (changes.as_str(), error),
            ("No uncommitted changes.\n", false)
        );
    }
    let (found, error) = server.call(8, "search_symbols", json!({ "query": "help" }), None);
    assert!(!error && found.contains("helper"), "{found}");
    let (text, error) = server.call(
        12,
        "search_text",
        json!({ "query": "helper() + 1", "path": "src" }),
        None,
    );
    assert!(
        !error && text.contains("src/lib.rs:6:5:     helper() + 1"),
        "{text}"
    );
    let (stored, error) = server.call(
        9,
        "manage_learnings",
        json!({
            "action": "store",
            "kind": "decision",
            "title": "Use helper for increments",
            "body": "entry() delegates to helper() so the base value lives in one place.",
            "symbol": "helper"
        }),
        None,
    );
    assert_eq!((stored.as_str(), error), ("Stored learning #1.\n", false));
    let (recalled, error) = server.call(
        10,
        "manage_learnings",
        json!({ "action": "query", "symbol": "helper" }),
        None,
    );
    assert!(
        !error && recalled.contains("#1 [decision] Use helper for increments"),
        "{recalled}"
    );

    let (bad, error) = server.call(11, "get_file_skeleton", json!({}), None);
    assert!(error && bad.starts_with("Invalid arguments: "), "{bad}");

    server.stop();
}

#[test]
fn modern_requests_need_no_handshake() {
    let (dir, _) = project();
    let mut server = Server::start(dir.path());
    let meta = modern_meta();

    let discover = server.request(1, "server/discover", json!({ "_meta": meta }));
    assert_eq!(
        discover["result"]["supportedVersions"][0], "2026-07-28",
        "{discover}"
    );

    let list = server.request(2, "tools/list", json!({ "_meta": meta }));
    assert_eq!(list["result"]["resultType"], "complete", "{list}");
    assert_eq!(
        list["result"]["tools"].as_array().unwrap().len(),
        TOOLS.len()
    );

    let (map, error) = server.call(3, "get_repo_map", json!({}), Some(&meta));
    assert!(!error && map.contains("src/lib.rs"), "{map}");

    server.stop();
}

#[test]
fn closing_stdin_right_away_exits_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    Server::start(dir.path()).stop();
}
