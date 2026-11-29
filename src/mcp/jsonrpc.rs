//! JSON-RPC 2.0 message codec for MCP (single messages only; batches are rejected).

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

pub const PARSE_ERROR: i64 = -32700;
pub const INVALID_REQUEST: i64 = -32600;
pub const METHOD_NOT_FOUND: i64 = -32601;
pub const INVALID_PARAMS: i64 = -32602;
pub const INTERNAL_ERROR: i64 = -32603;

/// Request id. MCP forbids `null` ids, so only strings and integers are accepted.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Id {
    Num(i64),
    Str(String),
}

impl Id {
    /// Converts a JSON value into an id; returns `None` for null, floats, objects, ...
    pub fn from_json(value: &Value) -> Option<Id> {
        match value {
            Value::Number(number) => number.as_i64().map(Id::Num),
            Value::String(text) => Some(Id::Str(text.clone())),
            _ => None,
        }
    }
}

/// A JSON-RPC error object.
#[derive(Clone, Debug, PartialEq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
    pub data: Option<Value>,
}

impl RpcError {
    pub fn new(code: i64, message: impl Into<String>) -> Self {
        RpcError {
            code,
            message: message.into(),
            data: None,
        }
    }

    pub fn invalid_params(message: impl Into<String>) -> Self {
        RpcError::new(INVALID_PARAMS, message)
    }

    pub fn with_data(mut self, data: Value) -> Self {
        self.data = Some(data);
        self
    }

    pub fn to_json(&self) -> Value {
        let mut error = json!({ "code": self.code, "message": self.message });
        if let Some(data) = &self.data {
            error["data"] = data.clone();
        }
        error
    }
}

/// One decoded inbound message.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Request {
        id: Id,
        method: String,
        params: Value,
    },
    Notification {
        method: String,
        params: Value,
    },
    /// A response to a server-initiated request (ignored by this server).
    Response {
        id: Option<Id>,
    },
}

/// Decoding failure: the id to answer (if known) and the error to send.
pub type DecodeError = (Option<Id>, RpcError);

/// Decodes one line of JSON text.
pub fn decode(line: &str) -> Result<Message, DecodeError> {
    let value: Value = serde_json::from_str(line).map_err(|e| {
        (
            None,
            RpcError::new(PARSE_ERROR, format!("Parse error: {e}")),
        )
    })?;
    let mut object = match value {
        Value::Object(object) => object,
        Value::Array(_) => return Err(invalid(None, "Batch requests are not supported")),
        _ => return Err(invalid(None, "A message must be a JSON object")),
    };
    if !object.contains_key("method")
        && (object.contains_key("result") || object.contains_key("error"))
    {
        let id = object.get("id").and_then(Id::from_json);
        return Ok(Message::Response { id });
    }
    let id = match object.get("id") {
        None => None,
        Some(raw) => match Id::from_json(raw) {
            Some(id) => Some(id),
            None => return Err(invalid(None, "id must be a string or an integer")),
        },
    };
    if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Err(invalid(id, "jsonrpc must be \"2.0\""));
    }
    let method = match object.remove("method") {
        Some(Value::String(method)) => method,
        Some(_) => return Err(invalid(id, "method must be a string")),
        None => return Err(invalid(id, "missing method")),
    };
    let params = match object.remove("params") {
        None | Some(Value::Null) => Value::Object(Map::new()),
        Some(params @ Value::Object(_)) => params,
        Some(_) if id.is_some() => {
            return Err((id, RpcError::invalid_params("params must be an object")));
        }
        Some(_) => Value::Object(Map::new()),
    };
    Ok(match id {
        Some(id) => Message::Request { id, method, params },
        None => Message::Notification { method, params },
    })
}

fn invalid(id: Option<Id>, message: &str) -> DecodeError {
    (id, RpcError::new(INVALID_REQUEST, message))
}

/// Builds a success response.
pub fn success(id: &Id, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

/// Builds an error response; `id` is `null` when the request id is unknown.
pub fn failure(id: Option<&Id>, error: &RpcError) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": error.to_json() })
}
