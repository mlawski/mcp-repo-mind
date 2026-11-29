//! The learnings database: lazy opening, writes and lookups by id.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};

use super::model::{Kind, Learning, LearningPatch, NewLearning};
use super::schema;
use crate::error::{AppError, Result};

/// Directory below the workspace root that holds the default database.
pub const DATA_DIR: &str = ".mcp-repo-mind";
/// File name of the default database inside `DATA_DIR`.
pub const DB_FILE: &str = "learnings.db";
/// Written into `DATA_DIR` so the database files never appear in `git status`.
pub const GITIGNORE: &str =
    "# Created by mcp-repo-mind: local learnings database, not for version control.\n*\n";

/// Columns decoded by `learning_from_row`, for queries that alias `learnings` as `l`.
pub(super) const COLUMNS: &str = "l.id, l.kind, l.title, l.body, l.module, l.symbol, l.tags, \
     l.created_at, l.updated_at, l.invalidated_at, l.invalid_reason";

/// The current UTC time as an SQL expression.
const NOW: &str = "strftime('%Y-%m-%dT%H:%M:%SZ', 'now')";

/// Outcome of `LearningStore::store`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Saved {
    pub id: i64,
    /// `false`: a valid learning with the same title, module and symbol was refreshed.
    pub created: bool,
}

/// Persistent learnings. The database file (and its directory) is created by
/// the first write; reads before that see an empty store.
pub struct LearningStore {
    path: PathBuf,
    /// Directory owned by the store and kept git-ignored (default location only).
    managed_dir: Option<PathBuf>,
    conn: Mutex<Option<Connection>>,
}

impl LearningStore {
    /// A store backed by `path`. Nothing is touched until first use.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        LearningStore {
            path: path.into(),
            managed_dir: None,
            conn: Mutex::new(None),
        }
    }

    /// The default store `<root>/.mcp-repo-mind/learnings.db`, in a directory
    /// that gets a `.gitignore`.
    pub fn in_workspace(root: &Path) -> Self {
        let dir = root.join(DATA_DIR);
        LearningStore {
            path: dir.join(DB_FILE),
            managed_dir: Some(dir),
            conn: Mutex::new(None),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Inserts a learning, or refreshes the valid one with the same title,
    /// module and symbol (kind, title casing, body and tags are replaced).
    pub fn store(&self, new: &NewLearning) -> Result<Saved> {
        self.write(|conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let existing: Option<i64> = tx
                .query_row(
                    "SELECT id FROM learnings
                     WHERE invalidated_at IS NULL AND title = ?1 COLLATE NOCASE
                       AND module IS ?2 AND symbol IS ?3
                     ORDER BY id LIMIT 1",
                    params![new.title, new.module, new.symbol],
                    |row| row.get(0),
                )
                .optional()?;
            let tags = new.tags.join(" ");
            let saved = match existing {
                Some(id) => {
                    tx.execute(
                        &format!(
                            "UPDATE learnings SET kind = ?1, title = ?2, body = ?3, tags = ?4, \
                             updated_at = {NOW} WHERE id = ?5"
                        ),
                        params![new.kind.as_str(), new.title, new.body, tags, id],
                    )?;
                    Saved { id, created: false }
                }
                None => {
                    tx.execute(
                        &format!(
                            "INSERT INTO learnings \
                             (kind, title, body, module, symbol, tags, created_at, updated_at) \
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6, {NOW}, {NOW})"
                        ),
                        params![
                            new.kind.as_str(),
                            new.title,
                            new.body,
                            new.module,
                            new.symbol,
                            tags
                        ],
                    )?;
                    Saved {
                        id: tx.last_insert_rowid(),
                        created: true,
                    }
                }
            };
            tx.commit()?;
            Ok(saved)
        })
    }

    /// Applies `patch` to a valid learning and returns the updated learning.
    pub fn update(&self, id: i64, patch: &LearningPatch) -> Result<Learning> {
        if patch.is_empty() {
            return Err(AppError::invalid(
                "nothing to update: pass title, body, kind, module, symbol or tags",
            ));
        }
        self.with_conn(false, |conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let current = fetch(&tx, id)?.ok_or_else(|| unknown(id))?;
            if let Some(at) = &current.invalidated_at {
                return Err(AppError::invalid(format!(
                    "learning #{id} was invalidated on {at}; store a new learning instead"
                )));
            }
            let next = patch.apply(&current);
            tx.execute(
                &format!(
                    "UPDATE learnings SET kind = ?1, title = ?2, body = ?3, module = ?4, \
                     symbol = ?5, tags = ?6, updated_at = {NOW} WHERE id = ?7"
                ),
                params![
                    next.kind.as_str(),
                    next.title,
                    next.body,
                    next.module,
                    next.symbol,
                    next.tags.join(" "),
                    id
                ],
            )?;
            let updated = fetch(&tx, id)?.ok_or_else(|| unknown(id))?;
            tx.commit()?;
            Ok(updated)
        })?
        .ok_or_else(|| unknown(id))
    }

    /// Soft-deletes a learning. Returns it, and `true` if this call invalidated
    /// it (`false`: it already was; the first reason is kept).
    pub fn invalidate(&self, id: i64, reason: &str) -> Result<(Learning, bool)> {
        self.with_conn(false, |conn| {
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let current = fetch(&tx, id)?.ok_or_else(|| unknown(id))?;
            if !current.is_valid() {
                return Ok((current, false));
            }
            tx.execute(
                &format!(
                    "UPDATE learnings SET invalidated_at = {NOW}, invalid_reason = ?1 \
                     WHERE id = ?2"
                ),
                params![reason, id],
            )?;
            let updated = fetch(&tx, id)?.ok_or_else(|| unknown(id))?;
            tx.commit()?;
            Ok((updated, true))
        })?
        .ok_or_else(|| unknown(id))
    }

    /// The learning with `id`, valid or not.
    pub fn get(&self, id: i64) -> Result<Option<Learning>> {
        Ok(self.read(|conn| fetch(conn, id))?.flatten())
    }

    /// Runs `f` on the connection; `Ok(None)` if no database file exists yet.
    pub(super) fn read<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<Option<T>> {
        self.with_conn(false, |conn| f(conn))
    }

    /// Runs `f` on the connection, creating the database if needed. Shared
    /// with `ledger.rs` (11.04), which records token savings in the same file.
    pub(super) fn write<T>(&self, f: impl FnOnce(&mut Connection) -> Result<T>) -> Result<T> {
        self.with_conn(true, f)?
            .ok_or_else(|| AppError::Db("the learnings database could not be opened".to_string()))
    }

    /// Opens the connection on first use. Without `create`, a missing file
    /// yields `Ok(None)` and nothing is created.
    fn with_conn<T>(
        &self,
        create: bool,
        f: impl FnOnce(&mut Connection) -> Result<T>,
    ) -> Result<Option<T>> {
        let mut guard = self.conn.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.is_none() {
            if !create && !self.path.exists() {
                return Ok(None);
            }
            *guard = Some(self.connect().map_err(|e| self.locate(e))?);
        }
        match guard.as_mut() {
            Some(conn) => f(conn).map(Some),
            None => Ok(None),
        }
    }

    fn connect(&self) -> Result<Connection> {
        let dir = self
            .managed_dir
            .as_deref()
            .or_else(|| self.path.parent())
            .filter(|dir| !dir.as_os_str().is_empty());
        if let Some(dir) = dir {
            fs::create_dir_all(dir)
                .map_err(|e| AppError::io(format!("creating {}", dir.display()), e))?;
        }
        if let Some(dir) = &self.managed_dir {
            let ignore = dir.join(".gitignore");
            if !ignore.exists() {
                fs::write(&ignore, GITIGNORE)
                    .map_err(|e| AppError::io(format!("writing {}", ignore.display()), e))?;
            }
        }
        let mut conn = Connection::open(&self.path)?;
        schema::configure(&conn)?;
        schema::migrate(&mut conn)?;
        Ok(conn)
    }

    /// Prefixes database errors with the file path.
    fn locate(&self, error: AppError) -> AppError {
        match error {
            AppError::Db(message) => AppError::Db(format!("{}: {message}", self.path.display())),
            other => other,
        }
    }
}

/// Decodes a row selected with `COLUMNS`.
pub(super) fn learning_from_row(row: &Row<'_>) -> rusqlite::Result<Learning> {
    let kind: String = row.get(1)?;
    let tags: String = row.get(6)?;
    Ok(Learning {
        id: row.get(0)?,
        // Unknown kinds (hand-edited rows) read as notes.
        kind: Kind::parse(&kind).unwrap_or(Kind::Note),
        title: row.get(2)?,
        body: row.get(3)?,
        module: row.get(4)?,
        symbol: row.get(5)?,
        tags: tags.split_whitespace().map(str::to_string).collect(),
        created_at: row.get(7)?,
        updated_at: row.get(8)?,
        invalidated_at: row.get(9)?,
        invalid_reason: row.get(10)?,
    })
}

fn fetch(conn: &Connection, id: i64) -> Result<Option<Learning>> {
    let sql = format!("SELECT {COLUMNS} FROM learnings l WHERE l.id = ?1");
    Ok(conn.query_row(&sql, [id], learning_from_row).optional()?)
}

fn unknown(id: i64) -> AppError {
    AppError::invalid(format!("no learning with id {id}"))
}
