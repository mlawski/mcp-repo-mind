mod common;

use mcp_repo_mind::render::estimate_tokens;
use mcp_repo_mind::tools::ToolError;
use serde_json::json;

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    common::write_tree(
        dir.path(),
        &[
            ("core/config.py", "def parse_config():\n    pass\n"),
            (
                "app/a.py",
                "from core.config import parse_config\nparse_config()\n",
            ),
            (
                "app/b.py",
                "parse_config()\n\ndef run_app():\n    parse_config()\n",
            ),
        ],
    );
    dir
}

#[test]
fn lists_ranked_definitions() {
    let dir = repo();
    let ctx = common::context(dir.path());
    let map = common::call_tool(&ctx, "get_repo_map", json!({})).unwrap();
    assert!(
        map.starts_with("Repo map: 2 of 2 symbols in 2 files\n"),
        "{map}"
    );
    let core = map.find("core/config.py:").expect("core listed");
    let app = map.find("app/b.py:").expect("app listed");
    assert!(core < app, "most referenced file first:\n{map}");
    assert!(map.contains("  L1-2: def parse_config()\n"));
}

#[test]
fn path_scopes_the_listing() {
    let dir = repo();
    let ctx = common::context(dir.path());
    let map = common::call_tool(&ctx, "get_repo_map", json!({ "path": "app" })).unwrap();
    assert_eq!(
        map,
        "Repo map: 1 of 1 symbol in 1 file\napp/b.py:\n  L3-4: def run_app()\n"
    );
}

#[test]
fn tiny_budgets_are_clamped() {
    let dir = repo();
    let ctx = common::context(dir.path());
    let map = common::call_tool(&ctx, "get_repo_map", json!({ "max_tokens": 1 })).unwrap();
    assert!(map.contains("parse_config"), "{map}");
    assert!(estimate_tokens(&map) <= 256);
}

#[test]
fn bad_path_is_rejected_and_empty_repo_is_explained() {
    let dir = repo();
    let ctx = common::context(dir.path());
    let result = common::call_tool(&ctx, "get_repo_map", json!({ "path": "nope" }));
    assert!(
        matches!(result, Err(ToolError::InvalidArgs(_))),
        "{result:?}"
    );

    let empty = tempfile::tempdir().unwrap();
    let ctx = common::context(empty.path());
    assert_eq!(
        common::call_tool(&ctx, "get_repo_map", json!(null)).unwrap(),
        "No definitions indexed.\n"
    );
}
