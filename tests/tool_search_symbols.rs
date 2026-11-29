mod common;

use mcp_repo_mind::tools::ToolError;
use serde_json::{Value, json};

const CONFIG_RS: &str = "\
pub struct Config {
    pub name: String,
}

pub fn parse_config() -> Config {
    todo!()
}

pub fn reconfigure() {}
";

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    common::write_tree(
        dir.path(),
        &[
            ("src/config.rs", CONFIG_RS),
            (
                "src/main.rs",
                "fn main() {\n    let _c = parse_config();\n    reconfigure();\n}\n",
            ),
            (
                "app/settings.py",
                "class ConfigLoader:\n    def load(self):\n        pass\n",
            ),
        ],
    );
    dir
}

fn search(dir: &tempfile::TempDir, args: Value) -> Result<String, ToolError> {
    let ctx = common::context(dir.path());
    common::call_tool(&ctx, "search_symbols", args)
}

#[test]
fn results_follow_the_fuzzy_tiers() {
    let dir = repo();
    let expected = "\
4 symbols match 'config'
src/config.rs:L1-3 struct Config | pub struct Config
app/settings.py:L1-3 class ConfigLoader | class ConfigLoader
src/config.rs:L5-7 function parse_config | pub fn parse_config() -> Config
src/config.rs:L9 function reconfigure | pub fn reconfigure()
";
    assert_eq!(
        search(&dir, json!({ "query": "config" })).unwrap(),
        expected
    );
}

#[test]
fn limit_kind_and_path_narrow_the_results() {
    let dir = repo();
    let limited = search(&dir, json!({ "query": "config", "limit": 1 })).unwrap();
    assert_eq!(
        limited,
        "4 symbols match 'config' (showing 1)\nsrc/config.rs:L1-3 struct Config | pub struct Config\n"
    );

    let functions = search(&dir, json!({ "query": "config", "kind": "function" })).unwrap();
    assert!(
        functions.starts_with("2 symbols match 'config'\nsrc/config.rs:L5-7 function parse_config"),
        "{functions}"
    );

    let app = search(&dir, json!({ "query": "config", "path": "app" })).unwrap();
    assert_eq!(
        app,
        "1 symbol matches 'config'\napp/settings.py:L1-3 class ConfigLoader | class ConfigLoader\n"
    );
}

#[test]
fn qualified_and_abbreviated_queries() {
    let dir = repo();
    assert_eq!(
        search(&dir, json!({ "query": "ConfigLoader.load" })).unwrap(),
        "1 symbol matches 'ConfigLoader.load'\napp/settings.py:L2-3 method ConfigLoader.load | def load(self)\n"
    );
    assert_eq!(
        search(&dir, json!({ "query": "ConfigLoader::load" })).unwrap(),
        "1 symbol matches 'ConfigLoader::load'\napp/settings.py:L2-3 method ConfigLoader.load | def load(self)\n"
    );
    let abbreviated = search(&dir, json!({ "query": "pc" })).unwrap();
    assert!(
        abbreviated.contains("\nsrc/config.rs:L5-7 function parse_config |"),
        "{abbreviated}"
    );
}

#[test]
fn equal_hits_are_ordered_deterministically() {
    let dir = tempfile::tempdir().unwrap();
    let body = "def helper_fn():\n    pass\n";
    common::write_tree(dir.path(), &[("util/b.py", body), ("util/a.py", body)]);
    let expected = "\
2 symbols match 'helper_fn'
util/a.py:L1-2 function helper_fn | def helper_fn()
util/b.py:L1-2 function helper_fn | def helper_fn()
";
    for _ in 0..3 {
        assert_eq!(
            search(&dir, json!({ "query": "helper_fn" })).unwrap(),
            expected
        );
    }
}

#[test]
fn no_matches_and_bad_arguments() {
    let dir = repo();
    assert_eq!(
        search(&dir, json!({ "query": "zzzz" })).unwrap(),
        "No symbols match 'zzzz'.\n"
    );
    for args in [
        json!({ "query": "  " }),
        json!({ "query": "config", "kind": "widget" }),
        json!({ "query": "config", "limit": "ten" }),
        json!({ "query": "config", "name": "x" }),
    ] {
        let result = search(&dir, args.clone());
        assert!(
            matches!(result, Err(ToolError::InvalidArgs(_))),
            "{args}: {result:?}"
        );
    }
}
