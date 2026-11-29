use mcp_repo_mind::tools::ToolError;
use mcp_repo_mind::tools::args::{clamp_or, parse_args};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Args {
    name: Option<String>,
    #[serde(default)]
    limit: Option<usize>,
}

#[test]
fn null_means_empty_object() {
    let args: Args = parse_args(Value::Null).unwrap();
    assert_eq!(
        args,
        Args {
            name: None,
            limit: None
        }
    );
}

#[test]
fn unknown_and_mistyped_fields_are_invalid_args() {
    let unknown = parse_args::<Args>(json!({"nmae": "x"})).unwrap_err();
    assert!(matches!(unknown, ToolError::InvalidArgs(ref m) if m.contains("nmae")));
    let mistyped = parse_args::<Args>(json!({"limit": -1})).unwrap_err();
    assert!(matches!(mistyped, ToolError::InvalidArgs(_)));
}

#[test]
fn clamp_or_applies_default_and_bounds() {
    assert_eq!(clamp_or(None, 10, 1, 50), 10);
    assert_eq!(clamp_or(Some(0), 10, 1, 50), 1);
    assert_eq!(clamp_or(Some(500), 10, 1, 50), 50);
    assert_eq!(clamp_or(Some(7), 10, 1, 50), 7);
}
