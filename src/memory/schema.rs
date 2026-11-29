//! SQLite schema of the learnings database: connection settings and migrations.

use std::time::Duration;

use rusqlite::{Connection, TransactionBehavior};

use crate::error::{AppError, Result};

/// Schema version kept in `PRAGMA user_version`.
pub const SCHEMA_VERSION: i64 = 2;
/// Marks the file as an mcp-repo-mind database (`PRAGMA application_id`, ASCII "MRMD").
pub const APPLICATION_ID: i64 = 0x4D52_4D44;
/// How long a statement waits while another process holds the write lock.
pub const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// Version 1: the `learnings` table and an external-content FTS5 index that
/// triggers keep in sync.
const SCHEMA_V1: &str = "
CREATE TABLE learnings (
    id             INTEGER PRIMARY KEY,
    kind           TEXT NOT NULL,
    title          TEXT NOT NULL,
    body           TEXT NOT NULL,
    module         TEXT,
    symbol         TEXT,
    tags           TEXT NOT NULL DEFAULT '',
    created_at     TEXT NOT NULL,
    updated_at     TEXT NOT NULL,
    invalidated_at TEXT,
    invalid_reason TEXT
);
CREATE INDEX learnings_module ON learnings(module);
CREATE INDEX learnings_symbol ON learnings(symbol);
CREATE VIRTUAL TABLE learnings_fts USING fts5(
    title, body, module, symbol, tags,
    content='learnings',
    content_rowid='id',
    tokenize='unicode61 remove_diacritics 2'
);
CREATE TRIGGER learnings_ai AFTER INSERT ON learnings BEGIN
    INSERT INTO learnings_fts(rowid, title, body, module, symbol, tags)
    VALUES (new.id, new.title, new.body, new.module, new.symbol, new.tags);
END;
CREATE TRIGGER learnings_ad AFTER DELETE ON learnings BEGIN
    INSERT INTO learnings_fts(learnings_fts, rowid, title, body, module, symbol, tags)
    VALUES ('delete', old.id, old.title, old.body, old.module, old.symbol, old.tags);
END;
CREATE TRIGGER learnings_au AFTER UPDATE OF title, body, module, symbol, tags ON learnings BEGIN
    INSERT INTO learnings_fts(learnings_fts, rowid, title, body, module, symbol, tags)
    VALUES ('delete', old.id, old.title, old.body, old.module, old.symbol, old.tags);
    INSERT INTO learnings_fts(rowid, title, body, module, symbol, tags)
    VALUES (new.id, new.title, new.body, new.module, new.symbol, new.tags);
END;
";

/// Version 2: estimated token savings, one row per UTC day and tool.
const SCHEMA_V2: &str = "
CREATE TABLE savings (
    day             TEXT NOT NULL,
    tool            TEXT NOT NULL,
    calls           INTEGER NOT NULL DEFAULT 0,
    baseline_tokens INTEGER NOT NULL DEFAULT 0,
    output_tokens   INTEGER NOT NULL DEFAULT 0,
    saved_tokens    INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (day, tool)
) WITHOUT ROWID;
";

/// Applies per-connection settings. Call once, right after opening.
pub fn configure(conn: &Connection) -> Result<()> {
    conn.busy_timeout(BUSY_TIMEOUT)?;
    // WAL lets other server instances read while one writes. File systems
    // without shared memory refuse it; SQLite then keeps its rollback journal.
    let _mode: String =
        conn.pragma_update_and_check(None, "journal_mode", "wal", |row| row.get(0))?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(())
}

/// Creates or upgrades the schema to `SCHEMA_VERSION`.
///
/// Fails on files written by a newer release and on SQLite files that belong
/// to another application.
pub fn migrate(conn: &mut Connection) -> Result<()> {
    if user_version(conn)? == SCHEMA_VERSION {
        return check_application(conn);
    }
    // IMMEDIATE takes the write lock up front, so two servers starting on the
    // same file cannot both create the schema; the version is re-read under it.
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version = user_version(&tx)?;
    if !(0..=SCHEMA_VERSION).contains(&version) {
        return Err(AppError::Db(format!(
            "the learnings database has schema version {version}, but this build supports \
             up to {SCHEMA_VERSION}; upgrade mcp-repo-mind"
        )));
    }
    if version == 0 {
        ensure_unused(&tx)?;
        tx.execute_batch(SCHEMA_V1)?;
        tx.pragma_update(None, "application_id", APPLICATION_ID)?;
    } else {
        check_application(&tx)?;
    }
    if version < 2 {
        tx.execute_batch(SCHEMA_V2)?;
    }
    // Later versions add `if version < N { ... }` steps here.
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    tx.commit()?;
    Ok(())
}

fn user_version(conn: &Connection) -> Result<i64> {
    Ok(conn.pragma_query_value(None, "user_version", |row| row.get(0))?)
}

fn application_id(conn: &Connection) -> Result<i64> {
    Ok(conn.pragma_query_value(None, "application_id", |row| row.get(0))?)
}

fn check_application(conn: &Connection) -> Result<()> {
    if application_id(conn)? == APPLICATION_ID {
        Ok(())
    } else {
        Err(not_ours())
    }
}

/// A version-0 file must be empty (new) before the schema is created in it.
fn ensure_unused(conn: &Connection) -> Result<()> {
    let tables: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table'",
        [],
        |row| row.get(0),
    )?;
    let app = application_id(conn)?;
    if tables > 0 || (app != 0 && app != APPLICATION_ID) {
        Err(not_ours())
    } else {
        Ok(())
    }
}

fn not_ours() -> AppError {
    AppError::Db("the file is not an mcp-repo-mind learnings database".to_string())
}
