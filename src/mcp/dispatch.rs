//! Routes decoded JSON-RPC messages to MCP handlers (synchronous, no I/O).

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::handlers;
use super::jsonrpc::{self, INVALID_REQUEST, Id, METHOD_NOT_FOUND, Message, RpcError};
use super::version::{self, Era};
use crate::log_debug;
use crate::tools::{Tool, ToolRegistry};

/// What the server loop must do after one input line.
pub enum Action {
    /// Send this JSON-RPC response now.
    Reply(Value),
    /// Run `tool` with `args` and answer request `id` when it finishes.
    CallTool {
        id: Id,
        era: Era,
        tool: Arc<dyn Tool>,
        args: Value,
    },
    /// Abort the in-flight call with this id; no response is sent for it.
    Cancel(Id),
    Nothing,
}

/// Protocol state machine for one connection.
pub struct Dispatcher {
    registry: Arc<ToolRegistry>,
    legacy_version: Option<&'static str>,
}

impl Dispatcher {
    pub fn new(registry: Arc<ToolRegistry>) -> Self {
        Dispatcher {
            registry,
            legacy_version: None,
        }
    }

    /// Version agreed in the legacy `initialize` handshake, if it happened.
    pub fn negotiated_version(&self) -> Option<&'static str> {
        self.legacy_version
    }

    pub fn handle_line(&mut self, line: &str) -> Action {
        match jsonrpc::decode(line) {
            Err((id, error)) => Action::Reply(jsonrpc::failure(id.as_ref(), &error)),
            Ok(Message::Response { id }) => {
                log_debug!("ignoring client response {id:?}");
                Action::Nothing
            }
            Ok(Message::Notification { method, params }) => notification(&method, &params),
            Ok(Message::Request { id, method, params }) => {
                match self.request(&id, &method, params) {
                    Ok(action) => action,
                    Err(error) => Action::Reply(jsonrpc::failure(Some(&id), &error)),
                }
            }
        }
    }

    fn request(&mut self, id: &Id, method: &str, params: Value) -> Result<Action, RpcError> {
        let era = version::detect_era(&params)?;
        let result = match (era, method) {
            (_, "ping") => json!({}),
            (Era::Legacy, "initialize") => self.initialize(&params)?,
            (Era::Modern, "server/discover") => handlers::discover_result(),
            (Era::Legacy, "server/discover") => {
                return Err(RpcError::invalid_params(
                    "server/discover requires _meta.\"io.modelcontextprotocol/protocolVersion\"",
                ));
            }
            (Era::Legacy, _) if self.legacy_version.is_none() => {
                return Err(RpcError::new(
                    INVALID_REQUEST,
                    "Server not initialized: send initialize first",
                ));
            }
            (_, "tools/list") => handlers::tools_list_result(&self.registry, era),
            (_, "tools/call") => return self.tool_call(id, era, params),
            _ => {
                return Err(RpcError::new(
                    METHOD_NOT_FOUND,
                    format!("Method not found: {method}"),
                ));
            }
        };
        Ok(Action::Reply(jsonrpc::success(
            id,
            handlers::finish(era, result),
        )))
    }

    fn initialize(&mut self, params: &Value) -> Result<Value, RpcError> {
        if self.legacy_version.is_some() {
            return Err(RpcError::new(INVALID_REQUEST, "Server already initialized"));
        }
        let requested = params.get("protocolVersion").and_then(Value::as_str);
        let negotiated = version::negotiate_legacy(requested);
        self.legacy_version = Some(negotiated);
        Ok(handlers::initialize_result(negotiated))
    }

    fn tool_call(&self, id: &Id, era: Era, mut params: Value) -> Result<Action, RpcError> {
        let name = match params.get("name") {
            Some(Value::String(name)) => name.clone(),
            _ => {
                return Err(RpcError::invalid_params(
                    "tools/call requires a string 'name'",
                ));
            }
        };
        let tool = self
            .registry
            .get(&name)
            .ok_or_else(|| RpcError::invalid_params(format!("Unknown tool: {name}")))?;
        let args = match params.get_mut("arguments").map(Value::take) {
            None | Some(Value::Null) => Value::Object(Map::new()),
            Some(args @ Value::Object(_)) => args,
            Some(_) => return Err(RpcError::invalid_params("'arguments' must be an object")),
        };
        Ok(Action::CallTool {
            id: id.clone(),
            era,
            tool,
            args,
        })
    }
}

fn notification(method: &str, params: &Value) -> Action {
    if method == "notifications/cancelled" {
        if let Some(id) = params.get("requestId").and_then(Id::from_json) {
            return Action::Cancel(id);
        }
    } else {
        log_debug!("ignoring notification {method}");
    }
    Action::Nothing
}
