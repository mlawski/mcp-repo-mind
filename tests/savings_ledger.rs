use mcp_repo_mind::memory::store::{DATA_DIR, DB_FILE};
use mcp_repo_mind::memory::{LearningStore, SavingsRow};
use tempfile::tempdir;

fn row(day: &str, tool: &str, numbers: [u64; 4]) -> SavingsRow {
    SavingsRow {
        day: day.to_string(),
        tool: tool.to_string(),
        calls: numbers[0],
        baseline_tokens: numbers[1],
        output_tokens: numbers[2],
        saved_tokens: numbers[3],
    }
}

#[test]
fn reading_an_empty_ledger_creates_nothing() {
    let dir = tempdir().unwrap();
    let store = LearningStore::in_workspace(dir.path());
    assert!(store.savings().unwrap().is_empty());
    assert!(!dir.path().join(DATA_DIR).exists());
}

#[test]
fn calls_add_up_per_day_and_tool() {
    let dir = tempdir().unwrap();
    let store = LearningStore::in_workspace(dir.path());
    store.record_savings("get_repo_map", 1000, 200).unwrap();
    store.record_savings("get_repo_map", 500, 100).unwrap();
    store.record_savings("find_references", 40, 90).unwrap();
    assert!(dir.path().join(DATA_DIR).join(DB_FILE).exists());

    let rows = store.savings().unwrap();
    assert_eq!(rows.len(), 2, "{rows:?}");
    let day = rows[0].day.clone();
    assert_eq!(day.len(), "2026-07-01".len(), "{day}");
    assert_eq!(
        rows,
        [
            row(&day, "find_references", [1, 40, 90, 0]),
            row(&day, "get_repo_map", [2, 1500, 300, 1200]),
        ]
    );
}

#[test]
fn rows_survive_reopening() {
    let dir = tempdir().unwrap();
    LearningStore::in_workspace(dir.path())
        .record_savings("read_symbol_source", 300, 30)
        .unwrap();

    let rows = LearningStore::in_workspace(dir.path()).savings().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].tool, "read_symbol_source");
    assert_eq!(
        [
            rows[0].calls,
            rows[0].baseline_tokens,
            rows[0].output_tokens,
            rows[0].saved_tokens
        ],
        [1, 300, 30, 270]
    );
}
