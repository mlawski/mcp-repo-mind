use std::path::Path;

use mcp_repo_mind::memory::schema::{SCHEMA_VERSION, configure, migrate};
use rusqlite::Connection;
use tempfile::tempdir;

fn open(path: &Path) -> Connection {
    let mut conn = Connection::open(path).unwrap();
    configure(&conn).unwrap();
    migrate(&mut conn).unwrap();
    conn
}

fn tables(conn: &Connection) -> Vec<String> {
    conn.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'table' \
         AND name IN ('learnings', 'savings') ORDER BY name",
    )
    .unwrap()
    .query_map([], |row| row.get(0))
    .unwrap()
    .collect::<Result<_, _>>()
    .unwrap()
}

fn user_version(conn: &Connection) -> i64 {
    conn.pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap()
}

#[test]
fn fresh_files_get_a_savings_table_keyed_by_day_and_tool() {
    let dir = tempdir().unwrap();
    let conn = open(&dir.path().join("l.db"));
    assert_eq!(tables(&conn), ["learnings", "savings"]);
    conn.execute(
        "INSERT INTO savings (day, tool, calls, baseline_tokens, output_tokens, saved_tokens) \
         VALUES ('2026-07-01', 'get_repo_map', 1, 100, 20, 80)",
        [],
    )
    .unwrap();
    let duplicate = conn.execute(
        "INSERT INTO savings (day, tool) VALUES ('2026-07-01', 'get_repo_map')",
        [],
    );
    assert!(duplicate.is_err(), "(day, tool) must be unique");
}

#[test]
fn version_1_files_are_upgraded_in_place() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("l.db");
    {
        let conn = open(&path);
        conn.execute(
            "INSERT INTO learnings (kind, title, body, tags, created_at, updated_at) \
             VALUES ('note', 'Keep me', 'body', '', 'now', 'now')",
            [],
        )
        .unwrap();
        conn.execute_batch("DROP TABLE savings; PRAGMA user_version = 1;")
            .unwrap();
    }

    let conn = open(&path);
    assert_eq!(user_version(&conn), SCHEMA_VERSION);
    assert_eq!(tables(&conn), ["learnings", "savings"]);
    let title: String = conn
        .query_row("SELECT title FROM learnings", [], |row| row.get(0))
        .unwrap();
    assert_eq!(title, "Keep me");
}
