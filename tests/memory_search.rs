use std::path::Path;

use mcp_repo_mind::memory::{Found, Kind, LearningStore, NewLearning, Query};
use tempfile::tempdir;

fn learning(
    kind: Kind,
    title: &str,
    body: &str,
    module: Option<&str>,
    symbol: Option<&str>,
    tags: &[&str],
) -> NewLearning {
    NewLearning {
        kind,
        title: title.to_string(),
        body: body.to_string(),
        module: module.map(str::to_string),
        symbol: symbol.map(str::to_string),
        tags: tags.iter().map(|t| t.to_string()).collect(),
    }
}

/// Five learnings with ids 1..=5.
fn seeded(root: &Path) -> LearningStore {
    let store = LearningStore::in_workspace(root);
    let rows = [
        learning(
            Kind::Decision,
            "Rank cache keyed by index generation",
            "RankCache recomputes PageRank only when the index generation changes.",
            Some("src/rank/cache.rs"),
            Some("RankCache"),
            &["cache", "perf"],
        ),
        learning(
            Kind::Bug,
            "Git child inherited stdin",
            "The git subprocess swallowed JSON-RPC messages until stdin was set to null.",
            Some("src/git"),
            Some("Git::run"),
            &["git"],
        ),
        learning(
            Kind::Convention,
            "Errors carry context",
            "Wrap io errors with AppError::io and a short description.",
            None,
            None,
            &[],
        ),
        learning(
            Kind::Gotcha,
            "Cache invalidation on rename",
            "Renamed files keep stale ranks until the next walk.",
            Some("src/rank"),
            None,
            &["cache"],
        ),
        learning(
            Kind::Note,
            "Gitx is unrelated",
            "Only here to test path boundaries.",
            Some("src/gitx"),
            Some("IndexManager.get"),
            &[],
        ),
    ];
    for row in &rows {
        store.store(row).unwrap();
    }
    store
}

fn ids(found: &Found) -> Vec<i64> {
    found.learnings.iter().map(|l| l.id).collect()
}

fn search(store: &LearningStore, query: Query) -> Vec<i64> {
    ids(&store.search(&query).unwrap())
}

fn text(words: &str) -> Query {
    Query {
        text: Some(words.to_string()),
        ..Query::default()
    }
}

fn module(path: &str) -> Query {
    Query {
        module: Some(path.to_string()),
        ..Query::default()
    }
}

fn symbol(name: &str) -> Query {
    Query {
        symbol: Some(name.to_string()),
        ..Query::default()
    }
}

#[test]
fn missing_database_is_an_empty_result() {
    let dir = tempdir().unwrap();
    let store = LearningStore::in_workspace(dir.path());
    assert_eq!(store.search(&text("cache")).unwrap(), Found::default());
    assert!(!dir.path().join(".mcp-repo-mind").exists());
}

#[test]
fn listing_without_text_is_newest_first() {
    let dir = tempdir().unwrap();
    let store = seeded(dir.path());
    let found = store.search(&Query::default()).unwrap();
    assert_eq!(ids(&found), [5, 4, 3, 2, 1]);
    assert_eq!((found.total, found.stored), (5, 5));
    assert_eq!(
        search(&store, text("   ")),
        [5, 4, 3, 2, 1],
        "blank text lists"
    );
}

#[test]
fn text_search_ranks_and_matches_prefixes() {
    let dir = tempdir().unwrap();
    let store = seeded(dir.path());
    assert_eq!(
        search(&store, text("rank")),
        [1, 4],
        "title match ranks first"
    );
    assert_eq!(search(&store, text("stdin")), [2]);
    assert_eq!(search(&store, text("generat")), [1]);
    assert_eq!(search(&store, text("zebra")), Vec::<i64>::new());
    let mut either = search(&store, text("stdin walk"));
    either.sort_unstable();
    assert_eq!(either, [2, 4], "any word may match");
}

#[test]
fn hostile_or_empty_text() {
    let dir = tempdir().unwrap();
    let store = seeded(dir.path());
    assert!(
        store
            .search(&text("NEAR(a b) title:x \"unterminated"))
            .is_ok()
    );
    let error = store.search(&text("--- ???")).unwrap_err().to_string();
    assert_eq!(error, "query '--- ???' contains no searchable words");
}

#[test]
fn kind_filter_combines_with_text() {
    let dir = tempdir().unwrap();
    let store = seeded(dir.path());
    let bugs = Query {
        kind: Some(Kind::Bug),
        ..Query::default()
    };
    assert_eq!(search(&store, bugs), [2]);
    let gotchas = Query {
        kind: Some(Kind::Gotcha),
        ..text("cache")
    };
    assert_eq!(search(&store, gotchas), [4]);
}

#[test]
fn module_filter_matches_contents_and_parents_only() {
    let dir = tempdir().unwrap();
    let store = seeded(dir.path());
    assert_eq!(search(&store, module("src/rank")), [4, 1]);
    assert_eq!(search(&store, module("src/rank/cache.rs")), [4, 1]);
    assert_eq!(search(&store, module("src/git")), [2], "not src/gitx");
    assert_eq!(search(&store, module("src/git/run.rs")), [2]);
    assert_eq!(search(&store, module("src")), [5, 4, 2, 1]);
    assert_eq!(search(&store, module("lib")), Vec::<i64>::new());
    let mut cached = search(
        &store,
        Query {
            module: Some("src/rank/cache.rs".to_string()),
            ..text("cache")
        },
    );
    cached.sort_unstable();
    assert_eq!(cached, [1, 4]);
}

#[test]
fn symbol_filter_matches_whole_qualified_segments() {
    let dir = tempdir().unwrap();
    let store = seeded(dir.path());
    assert_eq!(search(&store, symbol("Git::run")), [2]);
    assert_eq!(search(&store, symbol("run")), [2]);
    assert_eq!(search(&store, symbol("Repo::Git::run")), [2]);
    assert_eq!(search(&store, symbol("un")), Vec::<i64>::new());
    assert_eq!(search(&store, symbol("get")), [5]);
    assert_eq!(search(&store, symbol("RankCache")), [1]);
}

#[test]
fn invalidated_learnings_are_hidden_unless_requested() {
    let dir = tempdir().unwrap();
    let store = seeded(dir.path());
    store.invalidate(2, "fixed").unwrap();

    let bugs = Query {
        kind: Some(Kind::Bug),
        ..Query::default()
    };
    let found = store.search(&bugs).unwrap();
    assert_eq!((ids(&found), found.total, found.stored), (vec![], 0, 5));

    let all_bugs = Query {
        include_invalidated: true,
        ..bugs
    };
    assert_eq!(search(&store, all_bugs), [2]);
}

#[test]
fn limit_caps_the_page_but_not_the_total() {
    let dir = tempdir().unwrap();
    let store = seeded(dir.path());
    let page = Query {
        limit: 2,
        ..Query::default()
    };
    let found = store.search(&page).unwrap();
    assert_eq!(ids(&found), [5, 4]);
    assert_eq!(found.total, 5);
    let zero = Query {
        limit: 0,
        ..Query::default()
    };
    assert_eq!(search(&store, zero), [5], "limit is at least 1");
}
