use std::path::Path;

use mcp_repo_mind::memory::schema::{APPLICATION_ID, SCHEMA_VERSION, configure, migrate};
use rusqlite::Connection;
use tempfile::tempdir;

fn open(path: &Path) -> Connection {
    let mut conn = Connection::open(path).unwrap();
    configure(&conn).unwrap();
    migrate(&mut conn).unwrap();
    conn
}

fn pragma(conn: &Connection, name: &str) -> i64 {
    conn.pragma_query_value(None, name, |row| row.get(0))
        .unwrap()
}

fn hits(conn: &Connection, expression: &str) -> i64 {
    conn.query_row(
        "SELECT count(*) FROM learnings_fts WHERE learnings_fts MATCH ?1",
        [expression],
        |row| row.get(0),
    )
    .unwrap()
}

fn insert(conn: &Connection, title: &str, body: &str) -> i64 {
    conn.execute(
        "INSERT INTO learnings (kind, title, body, module, symbol, tags, created_at, updated_at)
         VALUES ('note', ?1, ?2, 'src/rank', NULL, 'perf', 'now', 'now')",
        [title, body],
    )
    .unwrap();
    conn.last_insert_rowid()
}

#[test]
fn fresh_file_gets_versioned_schema_in_wal_mode() {
    let dir = tempdir().unwrap();
    let conn = open(&dir.path().join("l.db"));
    assert_eq!(pragma(&conn, "user_version"), SCHEMA_VERSION);
    assert_eq!(pragma(&conn, "application_id"), APPLICATION_ID);
    let mode: String = conn
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .unwrap();
    assert_eq!(mode, "wal");
    let objects: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type IN ('table', 'trigger') AND name LIKE 'learnings%' AND name NOT LIKE 'learnings_fts_%' ORDER BY name")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        objects,
        [
            "learnings",
            "learnings_ad",
            "learnings_ai",
            "learnings_au",
            "learnings_fts"
        ]
    );
}

#[test]
fn migrating_again_keeps_data() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("l.db");
    let id = insert(&open(&path), "Keep me", "body");
    let mut conn = open(&path);
    migrate(&mut conn).unwrap();
    let title: String = conn
        .query_row("SELECT title FROM learnings WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(title, "Keep me");
}

#[test]
fn newer_schema_is_refused() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("l.db");
    open(&path).pragma_update(None, "user_version", 99).unwrap();
    let mut conn = Connection::open(&path).unwrap();
    let error = migrate(&mut conn).unwrap_err().to_string();
    assert!(error.contains("schema version 99"), "{error}");
    assert!(error.contains("upgrade mcp-repo-mind"), "{error}");
}

#[test]
fn foreign_databases_are_refused() {
    let dir = tempdir().unwrap();

    let with_table = dir.path().join("other.db");
    let mut conn = Connection::open(&with_table).unwrap();
    conn.execute_batch("CREATE TABLE notes (x TEXT);").unwrap();
    let error = migrate(&mut conn).unwrap_err().to_string();
    assert!(error.contains("not an mcp-repo-mind"), "{error}");

    let with_version = dir.path().join("versioned.db");
    let mut conn = Connection::open(&with_version).unwrap();
    conn.pragma_update(None, "user_version", SCHEMA_VERSION)
        .unwrap();
    let error = migrate(&mut conn).unwrap_err().to_string();
    assert!(error.contains("not an mcp-repo-mind"), "{error}");
}

#[test]
fn fts_index_follows_writes() {
    let mut conn = Connection::open_in_memory().unwrap();
    configure(&conn).unwrap();
    migrate(&mut conn).unwrap();

    let id = insert(&conn, "Cache invalidation", "Über ranks are stale");
    assert_eq!(hits(&conn, "cache"), 1);
    assert_eq!(hits(&conn, "uber"), 1, "diacritics are folded");
    assert_eq!(hits(&conn, "rank"), 1, "module column is indexed");
    assert_eq!(hits(&conn, "perf"), 1, "tags column is indexed");

    conn.execute(
        "UPDATE learnings SET invalidated_at = 'now', invalid_reason = 'x' WHERE id = ?1",
        [id],
    )
    .unwrap();
    assert_eq!(hits(&conn, "cache"), 1, "invalidation keeps the index");

    conn.execute(
        "UPDATE learnings SET title = 'Graph build' WHERE id = ?1",
        [id],
    )
    .unwrap();
    assert_eq!(hits(&conn, "cache"), 0);
    assert_eq!(hits(&conn, "graph"), 1);

    conn.execute("DELETE FROM learnings WHERE id = ?1", [id])
        .unwrap();
    assert_eq!(hits(&conn, "graph"), 0);
    assert_eq!(hits(&conn, "uber"), 0);
    conn.execute(
        "INSERT INTO learnings_fts(learnings_fts) VALUES ('integrity-check')",
        [],
    )
    .unwrap();
}
