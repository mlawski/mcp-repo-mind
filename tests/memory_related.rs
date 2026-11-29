use mcp_repo_mind::memory::store::DATA_DIR;
use mcp_repo_mind::memory::{
    Kind, Learning, LearningStore, NewLearning, Touched, related_to, symbols_match,
};
use tempfile::tempdir;

fn learning(id: i64, module: Option<&str>, symbol: Option<&str>) -> Learning {
    Learning {
        id,
        kind: Kind::Note,
        title: format!("Learning {id}"),
        body: String::new(),
        module: module.map(String::from),
        symbol: symbol.map(String::from),
        tags: Vec::new(),
        created_at: String::new(),
        updated_at: String::new(),
        invalidated_at: None,
        invalid_reason: None,
    }
}

fn touched(path: &str, symbols: &[&str]) -> Touched {
    Touched {
        path: path.to_string(),
        symbols: symbols.iter().map(|s| s.to_string()).collect(),
        moved: false,
    }
}

fn ids(learnings: Vec<Learning>, touched: &[Touched]) -> Vec<i64> {
    related_to(learnings, touched)
        .iter()
        .map(|learning| learning.id)
        .collect()
}

#[test]
fn modules_cover_their_files_and_subdirectories() {
    let learnings = vec![
        learning(1, Some("src"), None),
        learning(2, Some("src/git"), None),
        learning(3, Some("src/git/run.rs"), None),
        learning(4, Some("src/gitx"), None),
        learning(5, Some("docs"), None),
        learning(6, None, None),
    ];
    assert_eq!(ids(learnings, &[touched("src/git/run.rs", &[])]), [1, 2, 3]);
}

#[test]
fn symbols_match_on_whole_segments() {
    assert!(symbols_match("run", "Git::run"));
    assert!(symbols_match("Git::run", "run"));
    assert!(symbols_match("Repo::Git::run", "Git::run"));
    assert!(symbols_match("Store.add", "add"));
    assert!(!symbols_match("run", "un"));
    assert!(!symbols_match("xrun", "run"));
    assert!(!symbols_match("Git::run", "Git::start"));

    let learnings = vec![
        learning(1, None, Some("Git::run")),
        learning(2, None, Some("un")),
        learning(3, None, Some("start")),
    ];
    assert_eq!(
        ids(learnings, &[touched("src/git.rs", &["Repo::Git::run"])]),
        [1]
    );
}

#[test]
fn module_and_symbol_must_match_in_the_same_file() {
    let learnings = vec![
        learning(1, Some("src"), Some("helper")),
        learning(2, Some("docs"), Some("helper")),
        learning(3, Some("src"), Some("entry")),
    ];
    let changes = [
        touched("src/lib.rs", &["helper"]),
        touched("docs/guide.py", &[]),
    ];
    assert_eq!(ids(learnings, &changes), [1]);
}

#[test]
fn the_old_path_of_a_rename_touches_every_symbol() {
    let on_old_file = || vec![learning(1, Some("src/old.rs"), Some("anything"))];
    let mut old = touched("src/old.rs", &[]);
    assert!(ids(on_old_file(), std::slice::from_ref(&old)).is_empty());
    old.moved = true;
    assert_eq!(ids(on_old_file(), &[old]), [1]);
}

#[test]
fn anchored_loads_valid_anchored_learnings_newest_first() {
    let dir = tempdir().unwrap();
    let store = LearningStore::in_workspace(dir.path());
    assert!(store.anchored().unwrap().is_empty());
    assert!(!dir.path().join(DATA_DIR).exists());

    let new = |title: &str, module: Option<&str>, symbol: Option<&str>| NewLearning {
        kind: Kind::Gotcha,
        title: title.to_string(),
        body: "body".to_string(),
        module: module.map(String::from),
        symbol: symbol.map(String::from),
        tags: Vec::new(),
    };
    let on_module = store.store(&new("On a module", Some("src"), None)).unwrap();
    store.store(&new("Unanchored", None, None)).unwrap();
    let on_symbol = store.store(&new("On a symbol", None, Some("run"))).unwrap();
    let gone = store.store(&new("Invalidated", Some("src"), None)).unwrap();
    store.invalidate(gone.id, "obsolete").unwrap();

    let ids: Vec<i64> = store
        .anchored()
        .unwrap()
        .iter()
        .map(|learning| learning.id)
        .collect();
    assert_eq!(ids, [on_symbol.id, on_module.id]);
}
