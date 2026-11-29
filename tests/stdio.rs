use std::io::Write;
use std::process::{Command, Output, Stdio};

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_mcp-repo-mind");

fn run(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(BIN)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn the server binary");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn serves_a_session_with_clean_stdout() {
    let session = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"e2e","version":"0"}}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"ping"}"#,
    ]
    .join("\n")
        + "\n";
    let root = env!("CARGO_MANIFEST_DIR");
    let output = run(&["--root", root, "--log-level", "debug"], &session);
    assert!(output.status.success(), "{output:?}");

    let stdout = String::from_utf8(output.stdout).unwrap();
    let messages: Vec<Value> = stdout
        .lines()
        .map(|line| serde_json::from_str(line).expect("stdout must contain only JSON lines"))
        .collect();
    assert_eq!(messages.len(), 3);
    assert!(messages.iter().all(|message| message["jsonrpc"] == "2.0"));
    assert_eq!(messages[0]["result"]["serverInfo"]["name"], "mcp-repo-mind");
    assert!(messages[1]["result"]["tools"].is_array());
    assert_eq!(messages[2]["id"], 3);

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("[mcp-repo-mind]"),
        "logs go to stderr: {stderr}"
    );
}

#[test]
fn version_and_usage_errors() {
    let version = run(&["--version"], "");
    assert!(version.status.success());
    assert!(String::from_utf8_lossy(&version.stdout).starts_with("mcp-repo-mind "));

    let bad = run(&["--bogus"], "");
    assert_eq!(bad.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&bad.stderr).contains("--bogus"));
    assert!(bad.stdout.is_empty());
}
