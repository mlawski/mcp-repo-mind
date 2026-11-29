use std::process::{Command, Output};

use mcp_repo_mind::cli::{ENV_DB, ENV_LOG, ENV_ROOT};
use mcp_repo_mind::memory::LearningStore;
use mcp_repo_mind::memory::store::DATA_DIR;
use mcp_repo_mind::savings::NOTHING_RECORDED;
use serde_json::Value;
use tempfile::tempdir;

const BIN: &str = env!("CARGO_BIN_EXE_mcp-repo-mind");

fn run(args: &[&str]) -> Output {
    Command::new(BIN)
        .args(args)
        .env_remove(ENV_ROOT)
        .env_remove(ENV_DB)
        .env_remove(ENV_LOG)
        .output()
        .expect("run the binary")
}

fn stdout(output: &Output) -> String {
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout.clone()).unwrap()
}

#[test]
fn an_empty_ledger_prints_a_message_and_creates_nothing() {
    let dir = tempdir().unwrap();
    let root = dir.path().to_str().unwrap();
    assert_eq!(stdout(&run(&["gain", "--root", root])), NOTHING_RECORDED);
    assert!(!dir.path().join(DATA_DIR).exists());
}

#[test]
fn recorded_savings_are_reported_per_tool_and_per_day() {
    let dir = tempdir().unwrap();
    let store = LearningStore::in_workspace(dir.path());
    store.record_savings("get_repo_map", 1000, 200).unwrap();
    store.record_savings("find_references", 300, 100).unwrap();
    let day = store.savings().unwrap()[0].day.clone();
    drop(store);
    let root = dir.path().to_str().unwrap();

    let report: Value =
        serde_json::from_str(&stdout(&run(&["gain", "--json", "--root", root]))).unwrap();
    assert_eq!(report["group"], "tool");
    assert_eq!(report["rows"][0]["name"], "get_repo_map");
    assert_eq!(report["total"]["calls"], 2);
    assert_eq!(report["total"]["saved_tokens"], 1000);

    let text = stdout(&run(&["gain", "--root", root]));
    assert!(text.contains("\nget_repo_map  "), "{text}");
    let daily = stdout(&run(&["gain", "--daily", "--root", root]));
    assert!(
        daily.starts_with("Estimated token savings by day"),
        "{daily}"
    );
    assert!(daily.contains(&format!("\n{day}  ")), "{daily}");
}

#[test]
fn an_explicit_database_is_honored() {
    let dir = tempdir().unwrap();
    let db = dir.path().join("custom.db");
    LearningStore::new(db.clone())
        .record_savings("read_symbol_source", 80, 20)
        .unwrap();
    let root = dir.path().to_str().unwrap();
    let text = stdout(&run(&[
        "gain",
        "--root",
        root,
        "--db",
        db.to_str().unwrap(),
    ]));
    assert!(text.contains("read_symbol_source"), "{text}");
    assert_eq!(stdout(&run(&["gain", "--root", root])), NOTHING_RECORDED);
}

#[test]
fn errors_exit_with_one_and_usage_errors_with_two() {
    let dir = tempdir().unwrap();
    let missing = dir.path().join("missing");
    let failed = run(&["gain", "--root", missing.to_str().unwrap()]);
    assert_eq!(failed.status.code(), Some(1), "{failed:?}");
    assert!(String::from_utf8_lossy(&failed.stderr).starts_with("mcp-repo-mind: "));

    let usage = run(&["--daily"]);
    assert_eq!(usage.status.code(), Some(2), "{usage:?}");
}
