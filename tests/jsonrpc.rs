use mcp_repo_mind::mcp::jsonrpc::{
    INVALID_PARAMS, INVALID_REQUEST, Id, Message, PARSE_ERROR, RpcError, decode, failure, success,
};
use serde_json::json;

fn error_of(line: &str) -> (Option<Id>, i64) {
    let (id, error) = decode(line).expect_err("expected a decode error");
    (id, error.code)
}

#[test]
fn decodes_requests_with_numeric_and_string_ids() {
    let message = decode(r#"{"jsonrpc":"2.0","id":7,"method":"ping"}"#).unwrap();
    assert_eq!(
        message,
        Message::Request {
            id: Id::Num(7),
            method: "ping".into(),
            params: json!({}),
        }
    );
    let message =
        decode(r#"{"jsonrpc":"2.0","id":"a","method":"tools/list","params":{"x":1}}"#).unwrap();
    assert_eq!(
        message,
        Message::Request {
            id: Id::Str("a".into()),
            method: "tools/list".into(),
            params: json!({"x": 1}),
        }
    );
}

#[test]
fn decodes_notifications_and_ignorable_responses() {
    let message = decode(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).unwrap();
    assert_eq!(
        message,
        Message::Notification {
            method: "notifications/initialized".into(),
            params: json!({}),
        }
    );
    let message = decode(r#"{"jsonrpc":"2.0","id":3,"result":{}}"#).unwrap();
    assert_eq!(
        message,
        Message::Response {
            id: Some(Id::Num(3))
        }
    );
    let message = decode(r#"{"jsonrpc":"2.0","id":null,"error":{"code":1}}"#).unwrap();
    assert_eq!(message, Message::Response { id: None });
}

#[test]
fn rejects_malformed_messages() {
    assert_eq!(error_of("{not json"), (None, PARSE_ERROR));
    assert_eq!(error_of("[]"), (None, INVALID_REQUEST));
    assert_eq!(error_of("42"), (None, INVALID_REQUEST));
    assert_eq!(
        error_of(r#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#),
        (None, INVALID_REQUEST)
    );
    assert_eq!(
        error_of(r#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#),
        (None, INVALID_REQUEST)
    );
    assert_eq!(
        error_of(r#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#),
        (Some(Id::Num(1)), INVALID_REQUEST)
    );
    assert_eq!(
        error_of(r#"{"jsonrpc":"2.0","id":2,"method":5}"#),
        (Some(Id::Num(2)), INVALID_REQUEST)
    );
    assert_eq!(
        error_of(r#"{"jsonrpc":"2.0","id":4,"method":"x","params":[1]}"#),
        (Some(Id::Num(4)), INVALID_PARAMS)
    );
}

#[test]
fn builds_success_and_failure_responses() {
    assert_eq!(
        success(&Id::Num(1), json!({"ok": true})),
        json!({"jsonrpc": "2.0", "id": 1, "result": {"ok": true}})
    );
    let error = RpcError::new(-32022, "nope").with_data(json!({"x": 1}));
    assert_eq!(
        failure(Some(&Id::Str("q".into())), &error),
        json!({"jsonrpc": "2.0", "id": "q", "error": {"code": -32022, "message": "nope", "data": {"x": 1}}})
    );
    assert_eq!(
        failure(None, &RpcError::new(PARSE_ERROR, "bad")),
        json!({"jsonrpc": "2.0", "id": null, "error": {"code": PARSE_ERROR, "message": "bad"}})
    );
}
