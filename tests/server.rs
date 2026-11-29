use std::io;
use std::sync::Arc;
use std::time::Duration;

use mcp_repo_mind::mcp::server::serve;
use mcp_repo_mind::tools::{Behavior, Tool, ToolError, ToolRegistry, ToolSpec};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, Lines, duplex};
use tokio::task::JoinHandle;
use tokio::time::timeout;

/// A test tool: `echo` returns `text`, `sleep` waits 300 ms, `boom` panics.
struct TestTool(&'static str);

impl Tool for TestTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: self.0,
            title: self.0,
            description: "test tool",
            input_schema: json!({"type": "object"}),
            behavior: Behavior::ReadOnly,
        }
    }

    fn call(&self, args: Value) -> Result<String, ToolError> {
        match self.0 {
            "echo" => args["text"]
                .as_str()
                .map(str::to_string)
                .ok_or_else(|| ToolError::InvalidArgs("text is required".into())),
            "sleep" => {
                std::thread::sleep(Duration::from_millis(300));
                Ok("slept".into())
            }
            _ => panic!("boom"),
        }
    }
}

struct Client {
    input: DuplexStream,
    output: Lines<BufReader<DuplexStream>>,
    server: JoinHandle<io::Result<()>>,
}

impl Client {
    fn start() -> Client {
        let mut registry = ToolRegistry::new();
        for name in ["echo", "sleep", "boom"] {
            registry.register(TestTool(name)).unwrap();
        }
        let (input, server_in) = duplex(1 << 16);
        let (server_out, output) = duplex(1 << 16);
        let server = tokio::spawn(serve(
            BufReader::new(server_in),
            server_out,
            Arc::new(registry),
        ));
        Client {
            input,
            output: BufReader::new(output).lines(),
            server,
        }
    }

    async fn send(&mut self, message: Value) {
        let mut line = message.to_string();
        line.push('\n');
        self.input.write_all(line.as_bytes()).await.unwrap();
    }

    async fn recv(&mut self) -> Value {
        let line = timeout(Duration::from_secs(5), self.output.next_line())
            .await
            .expect("timed out waiting for a response")
            .unwrap()
            .expect("server closed the stream");
        serde_json::from_str(&line).unwrap()
    }

    async fn initialize(&mut self) {
        self.send(json!({"jsonrpc": "2.0", "id": 0, "method": "initialize",
            "params": {"protocolVersion": "2025-11-25", "capabilities": {}}}))
            .await;
        assert_eq!(self.recv().await["id"], 0);
    }

    /// Closes stdin and returns every remaining message.
    async fn finish(self) -> Vec<Value> {
        let Client {
            input,
            mut output,
            server,
        } = self;
        drop(input);
        let mut rest = Vec::new();
        while let Some(line) = output.next_line().await.unwrap() {
            rest.push(serde_json::from_str(&line).unwrap());
        }
        server.await.unwrap().unwrap();
        rest
    }
}

fn call(id: i64, tool: &str, arguments: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": {"name": tool, "arguments": arguments}})
}

#[tokio::test]
async fn calls_tools_and_reports_tool_errors() {
    let mut client = Client::start();
    client.initialize().await;
    client.send(call(1, "echo", json!({"text": "hi"}))).await;
    let ok = client.recv().await;
    assert_eq!(ok["id"], 1);
    assert_eq!(ok["result"]["content"][0]["text"], "hi");
    assert_eq!(ok["result"]["isError"], false);
    client.send(call(2, "echo", json!({}))).await;
    let failed = client.recv().await;
    assert_eq!(failed["result"]["isError"], true);
    assert_eq!(
        failed["result"]["content"][0]["text"],
        "Invalid arguments: text is required"
    );
    assert!(client.finish().await.is_empty());
}

#[tokio::test]
async fn slow_tool_does_not_block_other_requests() {
    let mut client = Client::start();
    client.initialize().await;
    client.send(call(1, "sleep", json!({}))).await;
    client
        .send(json!({"jsonrpc": "2.0", "id": 2, "method": "ping"}))
        .await;
    assert_eq!(client.recv().await["id"], 2);
    assert_eq!(client.recv().await["id"], 1);
}

#[tokio::test]
async fn cancelled_call_gets_no_response() {
    let mut client = Client::start();
    client.initialize().await;
    client.send(call(7, "sleep", json!({}))).await;
    client
        .send(
            json!({"jsonrpc": "2.0", "method": "notifications/cancelled",
            "params": {"requestId": 7, "reason": "user"}}),
        )
        .await;
    client
        .send(json!({"jsonrpc": "2.0", "id": 8, "method": "ping"}))
        .await;
    assert_eq!(client.recv().await["id"], 8);
    let rest = client.finish().await;
    assert!(rest.iter().all(|message| message["id"] != 7), "{rest:?}");
}

#[tokio::test]
async fn panicking_tool_returns_internal_error() {
    let mut client = Client::start();
    client.initialize().await;
    client.send(call(4, "boom", json!({}))).await;
    let crashed = client.recv().await;
    assert_eq!(crashed["id"], 4);
    assert_eq!(crashed["error"]["code"], -32603);
    client
        .send(json!({"jsonrpc": "2.0", "id": 5, "method": "ping"}))
        .await;
    assert_eq!(client.recv().await["id"], 5);
}

#[tokio::test]
async fn invalid_frames_get_parse_errors() {
    let mut client = Client::start();
    client.input.write_all(b"\xff\n{oops\n\n").await.unwrap();
    assert_eq!(client.recv().await["error"]["code"], -32700);
    assert_eq!(client.recv().await["error"]["code"], -32700);
    assert!(client.finish().await.is_empty());
}
