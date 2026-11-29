mod common;

use std::sync::Arc;

use mcp_repo_mind::memory::store::DATA_DIR;
use mcp_repo_mind::render::estimate_tokens;
use mcp_repo_mind::tools::Tool;
use mcp_repo_mind::tools::read_symbol::ReadSymbolTool;
use serde_json::json;
use tempfile::{TempDir, tempdir};

const LIB: &str = "pub fn one() -> u32 {\n    two()\n}\n\npub fn two() -> u32 {\n    2\n}\n";

fn repo() -> TempDir {
    let dir = tempdir().unwrap();
    common::write_tree(dir.path(), &[("src/lib.rs", LIB)]);
    dir
}

#[test]
fn each_metered_tool_records_its_estimate() {
    let dir = repo();
    let ctx = common::context(dir.path());
    let baseline = LIB.len().div_ceil(4) as u64;
    let calls = [
        ("get_repo_map", json!({})),
        ("get_file_skeleton", json!({ "path": "src/lib.rs" })),
        ("read_symbol_source", json!({ "name": "two" })),
        ("find_references", json!({ "name": "two" })),
    ];
    for (name, args) in calls {
        let text = common::call_tool(&ctx, name, args).unwrap();
        let output = estimate_tokens(&text) as u64;
        let rows = ctx.learnings.savings().unwrap();
        let row = rows
            .iter()
            .find(|row| row.tool == name)
            .unwrap_or_else(|| panic!("no row for {name}: {rows:?}"));
        assert_eq!(
            [
                row.calls,
                row.baseline_tokens,
                row.output_tokens,
                row.saved_tokens
            ],
            [1, baseline, output, baseline.saturating_sub(output)],
            "{name}:\n{text}"
        );
    }
    assert_eq!(ctx.learnings.savings().unwrap().len(), 4);
}

#[test]
fn metering_does_not_change_the_text() {
    let dir = repo();
    let ctx = common::context(dir.path());
    let args = json!({ "name": "one" });
    let direct = ReadSymbolTool::new(Arc::clone(&ctx))
        .call(args.clone())
        .unwrap();
    let metered = common::call_tool(&ctx, "read_symbol_source", args).unwrap();
    assert_eq!(metered, direct);
}

#[test]
fn other_tools_and_failed_calls_record_nothing() {
    let dir = repo();
    let ctx = common::context(dir.path());
    common::call_tool(&ctx, "search_symbols", json!({ "query": "one" })).unwrap();
    common::call_tool(&ctx, "manage_learnings", json!({ "action": "query" })).unwrap();
    let failed = common::call_tool(&ctx, "get_file_skeleton", json!({ "path": "src" }));
    assert!(failed.is_err(), "{failed:?}");
    assert!(ctx.learnings.savings().unwrap().is_empty());
    assert!(!dir.path().join(DATA_DIR).exists());
}
