mod common;

use mcp_repo_mind::tools::ToolError;
use mcp_repo_mind::tools::read_symbol::MAX_SYMBOL_LINES;
use serde_json::{Value, json};

const GEO: &str = "\
//! Geometry.

/// A point on the plane.
#[derive(Debug, Clone)]
pub struct Point {
    pub x: i32,
}

impl Point {
    /// Creates a point.
    pub fn new(x: i32) -> Self {
        Point { x }
    }
}

pub fn new() -> Point {
    Point::new(0)
}
";

const STORE: &str = "\
import functools


class Store:
    \"\"\"Keeps items.\"\"\"

    @functools.cache
    def add(self, item):
        return item
";

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    common::write_tree(
        dir.path(),
        &[
            ("src/geo.rs", GEO),
            ("app/store.py", STORE),
            ("other/shapes.rs", "pub struct Point;\n"),
        ],
    );
    dir
}

fn read(dir: &tempfile::TempDir, args: Value) -> Result<String, ToolError> {
    let ctx = common::context(dir.path());
    common::call_tool(&ctx, "read_symbol_source", args)
}

#[test]
fn includes_doc_comments_and_attributes() {
    let dir = repo();
    let out = read(
        &dir,
        json!({ "name": "Point", "kind": "struct", "path": "src" }),
    )
    .unwrap();
    let expected = "\
src/geo.rs:L3-7 struct Point
/// A point on the plane.
#[derive(Debug, Clone)]
pub struct Point {
    pub x: i32,
}

";
    assert_eq!(out, expected);
}

#[test]
fn qualified_names_select_methods() {
    let dir = repo();
    let expected = "\
src/geo.rs:L10-13 method Point::new
    /// Creates a point.
    pub fn new(x: i32) -> Self {
        Point { x }
    }

";
    assert_eq!(
        read(&dir, json!({ "name": "Point::new" })).unwrap(),
        expected
    );
    assert_eq!(
        read(&dir, json!({ "name": "Point.new" })).unwrap(),
        expected
    );

    let python = read(&dir, json!({ "name": "Store.add" })).unwrap();
    assert_eq!(
        python,
        "app/store.py:L7-9 method Store.add\n    @functools.cache\n    def add(self, item):\n        return item\n\n"
    );
}

#[test]
fn exact_matches_first_and_overflow_listed() {
    let dir = repo();
    let out = read(&dir, json!({ "name": "new", "max_matches": 1 })).unwrap();
    assert!(
        out.starts_with("src/geo.rs:L16-18 function new\npub fn new() -> Point {\n"),
        "{out}"
    );
    assert!(
        out.ends_with("1 more match (narrow with path, kind or a qualified name like Type::method):\nsrc/geo.rs:L10-13 method Point::new\n"),
        "{out}"
    );
}

#[test]
fn kind_and_path_filter_matches() {
    let dir = repo();
    let all = read(&dir, json!({ "name": "Point", "max_matches": 10 })).unwrap();
    assert!(all.contains("other/shapes.rs:L1 struct Point\n"), "{all}");
    assert!(all.contains("src/geo.rs:L9-14 impl Point\n"), "{all}");

    let imp = read(&dir, json!({ "name": "Point", "kind": "impl" })).unwrap();
    assert!(
        imp.starts_with("src/geo.rs:L9-14 impl Point\nimpl Point {\n"),
        "{imp}"
    );
    assert!(!imp.contains("struct"));

    let other = read(&dir, json!({ "name": "Point", "path": "other" })).unwrap();
    assert_eq!(
        other,
        "other/shapes.rs:L1 struct Point\npub struct Point;\n\n"
    );
}

#[test]
fn reads_a_file_created_after_indexing() {
    let dir = repo();
    let ctx = common::context(dir.path());
    assert!(common::call_tool(&ctx, "read_symbol_source", json!({ "name": "Point" })).is_ok());

    common::write_tree(dir.path(), &[("src/fresh.rs", "pub fn fresh_fn() {}\n")]);
    let out = common::call_tool(
        &ctx,
        "read_symbol_source",
        json!({ "name": "fresh_fn", "path": "src/fresh.rs" }),
    )
    .unwrap();
    assert_eq!(
        out,
        "src/fresh.rs:L1 function fresh_fn\npub fn fresh_fn() {}\n\n"
    );
}

#[test]
fn long_definitions_are_truncated() {
    let dir = tempfile::tempdir().unwrap();
    let body = "    let _ = 0;\n".repeat(MAX_SYMBOL_LINES + 50);
    let source = format!("fn huge() {{\n{body}}}\n");
    common::write_tree(dir.path(), &[("big.rs", &source)]);
    let out = read(&dir, json!({ "name": "huge" })).unwrap();
    let lines: Vec<&str> = out.trim_end().lines().collect();
    assert_eq!(
        lines[0],
        format!("big.rs:L1-{} function huge", MAX_SYMBOL_LINES + 52)
    );
    assert_eq!(lines.len(), MAX_SYMBOL_LINES + 2);
    assert!(
        lines[MAX_SYMBOL_LINES + 1].starts_with("... 52 more lines"),
        "{}",
        lines[MAX_SYMBOL_LINES + 1]
    );
}

#[test]
fn errors_are_reported() {
    let dir = repo();
    match read(&dir, json!({ "name": "Missing" })) {
        Err(ToolError::Failed(message)) => assert!(message.contains("search_symbols"), "{message}"),
        other => panic!("expected Failed, got {other:?}"),
    }
    for args in [
        json!({ "name": " :: " }),
        json!({ "name": "Point", "kind": "widget" }),
        json!({ "name": "Point", "path": "nope" }),
        json!({ "name": "Point", "limit": 2 }),
    ] {
        let result = read(&dir, args.clone());
        assert!(
            matches!(result, Err(ToolError::InvalidArgs(_))),
            "{args}: {result:?}"
        );
    }
}
