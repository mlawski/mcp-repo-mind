use std::fs;

use mcp_repo_mind::memory::store::{DATA_DIR, DB_FILE, GITIGNORE};
use mcp_repo_mind::memory::{Kind, LearningPatch, LearningStore, NewLearning, Saved};
use tempfile::tempdir;

fn note(title: &str, body: &str) -> NewLearning {
    NewLearning {
        kind: Kind::Note,
        title: title.to_string(),
        body: body.to_string(),
        module: None,
        symbol: None,
        tags: Vec::new(),
    }
}

#[test]
fn nothing_is_created_until_the_first_write() {
    let dir = tempdir().unwrap();
    let store = LearningStore::in_workspace(dir.path());
    assert_eq!(store.path(), dir.path().join(DATA_DIR).join(DB_FILE));

    assert_eq!(store.get(1).unwrap(), None);
    let error = store.invalidate(1, "x").unwrap_err().to_string();
    assert_eq!(error, "no learning with id 1");
    let patch = LearningPatch {
        body: Some("b".to_string()),
        ..LearningPatch::default()
    };
    assert!(store.update(1, &patch).is_err());
    assert!(!dir.path().join(DATA_DIR).exists());

    store.store(&note("First", "body")).unwrap();
    assert!(store.path().is_file());
    let ignore = fs::read_to_string(dir.path().join(DATA_DIR).join(".gitignore")).unwrap();
    assert_eq!(ignore, GITIGNORE);
}

#[test]
fn stored_fields_round_trip() {
    let dir = tempdir().unwrap();
    let store = LearningStore::in_workspace(dir.path());
    let new = NewLearning {
        kind: Kind::Bug,
        title: "Git child inherited stdin".to_string(),
        body: "Set stdin to null.\nOtherwise JSON-RPC input is lost.".to_string(),
        module: Some("src/git/run.rs".to_string()),
        symbol: Some("Git::run".to_string()),
        tags: vec!["git".to_string(), "stdin".to_string()],
    };
    let saved = store.store(&new).unwrap();
    assert_eq!(
        saved,
        Saved {
            id: 1,
            created: true
        }
    );

    let learning = store.get(1).unwrap().unwrap();
    assert_eq!(learning.kind, Kind::Bug);
    assert_eq!(learning.title, new.title);
    assert_eq!(learning.body, new.body);
    assert_eq!(learning.module, new.module);
    assert_eq!(learning.symbol, new.symbol);
    assert_eq!(learning.tags, new.tags);
    assert!(learning.is_valid());
    assert_eq!(learning.created_at, learning.updated_at);
    assert_eq!(learning.created_at.len(), 20, "{}", learning.created_at);
    assert!(learning.created_at.ends_with('Z'));
}

#[test]
fn same_title_module_and_symbol_refreshes() {
    let dir = tempdir().unwrap();
    let store = LearningStore::in_workspace(dir.path());
    let mut first = note("Cache keys", "v1");
    first.module = Some("src".to_string());
    assert_eq!(
        store.store(&first).unwrap(),
        Saved {
            id: 1,
            created: true
        }
    );

    let mut again = note("cache KEYS", "v2");
    again.module = Some("src".to_string());
    again.kind = Kind::Decision;
    assert_eq!(
        store.store(&again).unwrap(),
        Saved {
            id: 1,
            created: false
        }
    );
    let learning = store.get(1).unwrap().unwrap();
    assert_eq!(learning.title, "cache KEYS");
    assert_eq!(learning.body, "v2");
    assert_eq!(learning.kind, Kind::Decision);

    let other_module = note("Cache keys", "v3");
    assert_eq!(
        store.store(&other_module).unwrap(),
        Saved {
            id: 2,
            created: true
        }
    );
}

#[test]
fn updates_apply_patches_to_valid_learnings_only() {
    let dir = tempdir().unwrap();
    let store = LearningStore::in_workspace(dir.path());
    let mut new = note("Title", "Old body");
    new.module = Some("src/a.rs".to_string());
    store.store(&new).unwrap();

    let patch = LearningPatch {
        body: Some("New body".to_string()),
        module: Some(None),
        tags: Some(vec!["x".to_string()]),
        ..LearningPatch::default()
    };
    let updated = store.update(1, &patch).unwrap();
    assert_eq!(updated.title, "Title");
    assert_eq!(updated.body, "New body");
    assert_eq!(updated.module, None);
    assert_eq!(updated.tags, ["x"]);

    let error = store
        .update(1, &LearningPatch::default())
        .unwrap_err()
        .to_string();
    assert!(error.starts_with("nothing to update"), "{error}");
    let error = store.update(9, &patch).unwrap_err().to_string();
    assert_eq!(error, "no learning with id 9");

    store.invalidate(1, "obsolete").unwrap();
    let error = store.update(1, &patch).unwrap_err().to_string();
    assert!(error.contains("learning #1 was invalidated on"), "{error}");
}

#[test]
fn invalidation_is_soft_and_keeps_the_first_reason() {
    let dir = tempdir().unwrap();
    let store = LearningStore::in_workspace(dir.path());
    store.store(&note("Old approach", "Use X.")).unwrap();

    let (learning, newly) = store.invalidate(1, "superseded").unwrap();
    assert!(newly);
    assert!(!learning.is_valid());
    assert_eq!(learning.invalid_reason.as_deref(), Some("superseded"));

    let (learning, newly) = store.invalidate(1, "again").unwrap();
    assert!(!newly);
    assert_eq!(learning.invalid_reason.as_deref(), Some("superseded"));
    assert!(store.get(1).unwrap().is_some(), "row is kept");

    let new = store.store(&note("Old approach", "Use Y.")).unwrap();
    assert_eq!(
        new,
        Saved {
            id: 2,
            created: true
        },
        "invalidated rows are not refreshed"
    );
}

#[test]
fn learnings_survive_reopening() {
    let dir = tempdir().unwrap();
    {
        let store = LearningStore::in_workspace(dir.path());
        store.store(&note("Persistent", "yes")).unwrap();
    }
    let store = LearningStore::in_workspace(dir.path());
    assert_eq!(store.get(1).unwrap().unwrap().title, "Persistent");
}

#[test]
fn explicit_paths_get_parent_directories_but_no_gitignore() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("nested").join("deeper").join("memory.db");
    let store = LearningStore::new(&path);
    store.store(&note("Elsewhere", "body")).unwrap();
    assert!(path.is_file());
    assert!(!path.with_file_name(".gitignore").exists());
}

#[test]
fn foreign_files_are_reported_with_their_path() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("notes.txt");
    fs::write(
        &path,
        "this is not sqlite, just a text file of some length ......",
    )
    .unwrap();
    let store = LearningStore::new(&path);
    let error = store.get(1).unwrap_err().to_string();
    assert!(error.starts_with("database error: "), "{error}");
    assert!(error.contains("notes.txt"), "{error}");
}
