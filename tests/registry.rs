use mcp_repo_mind::error::AppError;
use mcp_repo_mind::tools::{Behavior, Tool, ToolError, ToolRegistry, ToolSpec};
use serde_json::{Value, json};

struct Fixed {
    name: &'static str,
    behavior: Behavior,
    schema: Value,
}

impl Fixed {
    fn new(name: &'static str, behavior: Behavior) -> Self {
        Fixed {
            name,
            behavior,
            schema: json!({"type": "object"}),
        }
    }
}

impl Tool for Fixed {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: self.name,
            title: "Fixed",
            description: "Returns its own name",
            input_schema: self.schema.clone(),
            behavior: self.behavior,
        }
    }

    fn call(&self, _args: Value) -> Result<String, ToolError> {
        Ok(self.name.to_string())
    }
}

#[test]
fn registers_and_finds_tools_in_order() {
    let mut registry = ToolRegistry::new();
    assert!(registry.is_empty());
    registry
        .register(Fixed::new("b_tool", Behavior::ReadOnly))
        .unwrap();
    registry
        .register(Fixed::new("a.tool-2", Behavior::ReadOnly))
        .unwrap();
    assert_eq!(registry.len(), 2);
    assert_eq!(registry.names(), vec!["b_tool", "a.tool-2"]);
    let tool = registry.get("a.tool-2").expect("registered tool");
    assert_eq!(tool.call(json!({})).unwrap(), "a.tool-2");
    assert!(registry.get("missing").is_none());
}

#[test]
fn definitions_carry_annotations() {
    let mut registry = ToolRegistry::new();
    registry
        .register(Fixed::new("read", Behavior::ReadOnly))
        .unwrap();
    let mutating = Behavior::Mutating {
        destructive: true,
        idempotent: false,
    };
    registry.register(Fixed::new("write", mutating)).unwrap();
    let definitions = registry.definitions();
    assert_eq!(definitions[0]["name"], "read");
    assert_eq!(definitions[0]["inputSchema"], json!({"type": "object"}));
    assert_eq!(definitions[0]["annotations"]["readOnlyHint"], true);
    assert_eq!(definitions[0]["annotations"]["openWorldHint"], false);
    assert!(
        definitions[0]["annotations"]
            .get("destructiveHint")
            .is_none()
    );
    assert_eq!(definitions[1]["annotations"]["readOnlyHint"], false);
    assert_eq!(definitions[1]["annotations"]["destructiveHint"], true);
    assert_eq!(definitions[1]["annotations"]["idempotentHint"], false);
}

#[test]
fn rejects_bad_registrations() {
    let mut registry = ToolRegistry::new();
    registry
        .register(Fixed::new("dup", Behavior::ReadOnly))
        .unwrap();
    assert!(
        registry
            .register(Fixed::new("dup", Behavior::ReadOnly))
            .is_err()
    );
    assert!(
        registry
            .register(Fixed::new("", Behavior::ReadOnly))
            .is_err()
    );
    assert!(
        registry
            .register(Fixed::new("has space", Behavior::ReadOnly))
            .is_err()
    );
    let mut bad_schema = Fixed::new("arrayish", Behavior::ReadOnly);
    bad_schema.schema = json!({"type": "array"});
    assert!(registry.register(bad_schema).is_err());
    assert_eq!(registry.len(), 1);
}

#[test]
fn app_errors_map_to_tool_errors() {
    let invalid: ToolError = AppError::invalid("path escapes the workspace").into();
    assert_eq!(
        invalid.to_string(),
        "Invalid arguments: path escapes the workspace"
    );
    let failed: ToolError = AppError::Git("not a repository".into()).into();
    assert!(matches!(failed, ToolError::Failed(_)));
    assert_eq!(failed.to_string(), "git error: not a repository");
}
