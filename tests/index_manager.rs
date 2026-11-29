use std::fs;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use mcp_repo_mind::index::IndexManager;
use mcp_repo_mind::workspace::{WalkOptions, Workspace};

fn manager(root: &std::path::Path, debounce: Duration) -> IndexManager {
    let workspace = Workspace::open(root).expect("open");
    IndexManager::new(workspace, WalkOptions::default()).with_debounce(debounce)
}

#[test]
fn builds_lazily_and_keeps_unchanged_snapshots() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(dir.path().join("a.rs"), "fn one() {}\n").expect("write");
    let manager = manager(dir.path(), Duration::ZERO);
    assert!(manager.peek().is_none());

    let first = manager.current();
    assert_eq!(first.files.len(), 1);
    let again = manager.current();
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!(again.generation, 1);

    fs::write(dir.path().join("b.rs"), "fn two() {}\n").expect("write");
    let changed = manager.current();
    assert_eq!(changed.files.len(), 2);
    assert_eq!(changed.generation, 2);
    assert_eq!(changed.defs_named("two").len(), 1);
    assert_eq!(first.files.len(), 1, "old snapshots are immutable");
}

#[test]
fn debounce_defers_rechecks_until_invalidated() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(dir.path().join("a.rs"), "fn one() {}\n").expect("write");
    let manager = manager(dir.path(), Duration::from_secs(3600));
    assert_eq!(manager.current().files.len(), 1);

    fs::write(dir.path().join("b.rs"), "fn two() {}\n").expect("write");
    assert_eq!(
        manager.current().files.len(),
        1,
        "within the debounce window"
    );

    manager.invalidate();
    assert_eq!(manager.current().files.len(), 2);
}

#[test]
fn warm_up_builds_in_the_background() {
    let dir = tempfile::tempdir().expect("tempdir");
    fs::write(dir.path().join("a.py"), "def one():\n    pass\n").expect("write");
    let manager = Arc::new(manager(dir.path(), Duration::from_secs(3600)));
    manager.warm_up();
    let deadline = Instant::now() + Duration::from_secs(10);
    while manager.peek().is_none() {
        assert!(Instant::now() < deadline, "warm-up did not finish");
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(manager.current().defs_named("one").len(), 1);
}
