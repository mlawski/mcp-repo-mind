mod common;

use mcp_repo_mind::tools::ToolError;
use mcp_repo_mind::tools::build_registry;
use serde_json::json;

const LIB: &str =
    "pub struct Config {\n    pub name: String,\n}\n\npub fn load() -> Config {\n    todo!()\n}\n";

#[test]
fn is_registered_as_read_only() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = common::context(dir.path());
    let registry = build_registry(&ctx).unwrap();
    let definition = registry
        .definitions()
        .into_iter()
        .find(|d| d["name"] == "get_file_skeleton")
        .expect("listed");
    assert_eq!(definition["annotations"]["readOnlyHint"], true);
    assert_eq!(definition["inputSchema"]["required"], json!(["path"]));
}

#[test]
fn renders_the_current_file_contents() {
    let dir = tempfile::tempdir().unwrap();
    common::write_tree(dir.path(), &[("src/lib.rs", LIB)]);
    let ctx = common::context(dir.path());

    let out =
        common::call_tool(&ctx, "get_file_skeleton", json!({ "path": "src/lib.rs" })).unwrap();
    assert!(out.starts_with("src/lib.rs (rust, 7 lines)\n"), "{out}");
    assert!(
        out.contains("L5-7: pub fn load() -> Config { ... }"),
        "{out}"
    );

    common::write_tree(dir.path(), &[("src/lib.rs", "pub fn renamed() {}\n")]);
    let out =
        common::call_tool(&ctx, "get_file_skeleton", json!({ "path": "src/lib.rs" })).unwrap();
    assert!(out.contains("L1: pub fn renamed() { ... }"), "{out}");
    assert!(!out.contains("load"));
}

#[test]
fn bad_arguments_are_invalid_args() {
    let dir = tempfile::tempdir().unwrap();
    common::write_tree(dir.path(), &[("src/lib.rs", LIB)]);
    let ctx = common::context(dir.path());
    for args in [
        json!({}),
        json!({ "path": "src/lib.rs", "extra": 1 }),
        json!({ "path": "src" }),
        json!({ "path": "../elsewhere.rs" }),
    ] {
        let result = common::call_tool(&ctx, "get_file_skeleton", args.clone());
        assert!(
            matches!(result, Err(ToolError::InvalidArgs(_))),
            "{args}: {result:?}"
        );
    }
}
