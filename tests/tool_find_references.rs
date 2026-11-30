mod common;

use mcp_repo_mind::tools::ToolError;
use serde_json::{Value, json};

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    common::write_tree(
        dir.path(),
        &[
            (
                "src/server.rs",
                "pub struct Server;\n\nimpl Server {\n    pub fn start(&self) {}\n}\n",
            ),
            (
                "src/main.rs",
                "fn main() {\n    let server = make();\n    server.start();\n    server.start();\n}\n",
            ),
            ("app/run.py", "def run(server):\n    server.start()\n"),
            ("boot.py", "start_all()\n"),
        ],
    );
    dir
}

fn refs(dir: &tempfile::TempDir, args: Value) -> Result<String, ToolError> {
    let ctx = common::context(dir.path());
    common::call_tool(&ctx, "find_references", args)
}

#[test]
fn lists_sites_with_enclosing_definitions() {
    let dir = repo();
    let expected = "\
References to 'start': 3 in 2 files
app/run.py:2:12 call in run: server.start()
src/main.rs:3:12 call in main: server.start();
src/main.rs:4:12 call in main: server.start();
";
    assert_eq!(refs(&dir, json!({ "name": "start" })).unwrap(), expected);
}

#[test]
fn top_level_sites_have_no_enclosing_definition() {
    let dir = repo();
    assert_eq!(
        refs(&dir, json!({ "name": "start_all" })).unwrap(),
        "References to 'start_all': 1 in 1 file\nboot.py:1:1 call: start_all()\n"
    );
}

#[test]
fn definitions_honor_qualified_names_and_scope() {
    let dir = repo();
    let expected = "\
Note: 'Server::start' is searched as identifier 'start'; receiver types and lexical bindings are not resolved. Qualification only filters listed definitions.
Definitions of 'Server::start':
src/server.rs:L4 method Server::start
References to 'start': 2 in 1 file
src/main.rs:3:12 call in main: server.start();
src/main.rs:4:12 call in main: server.start();
";
    let out = refs(
        &dir,
        json!({ "name": "Server::start", "path": "src", "include_definitions": true }),
    )
    .unwrap();
    assert_eq!(out, expected);
}

#[test]
fn truncated_output_reports_the_indexed_total() {
    let dir = repo();
    let expected = "\
References to 'start': showing 1 of 3 in 2 files
app/run.py:2:12 call in run: server.start()
(narrow with path or raise max_results to see more)
";
    assert_eq!(
        refs(&dir, json!({ "name": "start", "max_results": 1 })).unwrap(),
        expected
    );
}

#[test]
fn missing_names_and_bad_arguments() {
    let dir = repo();
    assert_eq!(
        refs(&dir, json!({ "name": "nothing_here", "path": "src" })).unwrap(),
        "No references to 'nothing_here' found under 'src'.\n"
    );
    assert_eq!(
        refs(
            &dir,
            json!({ "name": "nothing_here", "include_definitions": true })
        )
        .unwrap(),
        "No definitions of 'nothing_here' found.\nNo references to 'nothing_here' found.\n"
    );
    for args in [
        json!({}),
        json!({ "name": "" }),
        json!({ "name": "start", "path": "missing" }),
        json!({ "name": "start", "max_results": -1 }),
    ] {
        let result = refs(&dir, args.clone());
        assert!(
            matches!(result, Err(ToolError::InvalidArgs(_))),
            "{args}: {result:?}"
        );
    }
}

#[test]
fn reports_collisions_even_when_usage_scope_excludes_definitions() {
    let dir = repo();
    common::write_tree(
        dir.path(),
        &[(
            "other.rs",
            "struct Worker;\nimpl Worker { fn start(&self) {} }\n",
        )],
    );
    let out = refs(&dir, json!({ "name": "start", "path": "app" })).unwrap();
    assert!(
        out.starts_with(
            "Ambiguous identifier 'start': 2 indexed definitions across the workspace. \
             Usages are name matches, not resolved bindings.\n"
        ),
        "{out}"
    );
    assert!(out.contains("other.rs:L2 method Worker::start"), "{out}");
    assert!(
        out.contains("src/server.rs:L4 method Server::start"),
        "{out}"
    );
    assert!(out.contains("app/run.py:2:12 call in run"), "{out}");
    assert!(!out.contains("src/main.rs:3:12 call"), "{out}");

    let qualified = refs(&dir, json!({ "name": "Server::start" })).unwrap();
    assert!(
        qualified.contains("receiver types and lexical bindings are not resolved"),
        "{qualified}"
    );
    assert!(
        qualified.contains("Ambiguous identifier 'start': 2"),
        "{qualified}"
    );
}

#[test]
fn ambiguity_candidates_are_bounded_and_do_not_consume_usage_limit() {
    let dir = tempfile::tempdir().unwrap();
    for i in 0..12 {
        common::write_tree(
            dir.path(),
            &[(&format!("def{i:02}.py"), "def run():\n    pass\n")],
        );
    }
    common::write_tree(dir.path(), &[("use.py", "run()\nrun()\n")]);
    let out = refs(&dir, json!({ "name": "run", "max_results": 1 })).unwrap();
    assert!(out.contains("Ambiguous identifier 'run': 12"), "{out}");
    assert!(out.contains("def09.py:L1-2 function run"), "{out}");
    assert!(!out.contains("def10.py:"), "{out}");
    assert!(out.contains("(2 more definitions;"), "{out}");
    assert!(out.contains("showing 1 of 2 in 1 file"), "{out}");
}

#[test]
fn incomplete_index_does_not_imply_exhaustive_reference_results() {
    let dir = repo();
    common::write_tree(dir.path(), &[("large.rs", &" ".repeat(1024 * 1024 + 1))]);
    let out = refs(&dir, json!({ "name": "start" })).unwrap();
    assert!(
        out.starts_with(
            "Note: the index is incomplete; additional definitions or usages may exist.\n"
        ),
        "{out}"
    );
    assert!(out.contains("References to 'start': 3 in 2 files"), "{out}");
}
