//! The token-savings ledger: per-day, per-tool totals kept in the learnings database.

use rusqlite::{Row, params};

use super::store::LearningStore;
use crate::error::Result;

/// One tool's totals for one UTC day.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavingsRow {
    /// `YYYY-MM-DD`.
    pub day: String,
    pub tool: String,
    pub calls: u64,
    pub baseline_tokens: u64,
    pub output_tokens: u64,
    pub saved_tokens: u64,
}

const RECORD: &str = "
INSERT INTO savings (day, tool, calls, baseline_tokens, output_tokens, saved_tokens)
VALUES (date('now'), ?1, 1, ?2, ?3, ?4)
ON CONFLICT (day, tool) DO UPDATE SET
    calls           = calls + 1,
    baseline_tokens = baseline_tokens + excluded.baseline_tokens,
    output_tokens   = output_tokens + excluded.output_tokens,
    saved_tokens    = saved_tokens + excluded.saved_tokens
";

const SELECT: &str = "
SELECT day, tool, calls, baseline_tokens, output_tokens, saved_tokens
FROM savings
ORDER BY day, tool
";

impl LearningStore {
    /// Adds one call of `tool` to today's totals, creating the database if needed.
    pub fn record_savings(
        &self,
        tool: &str,
        baseline_tokens: usize,
        output_tokens: usize,
    ) -> Result<()> {
        let saved = baseline_tokens.saturating_sub(output_tokens);
        self.write(|conn| {
            conn.execute(
                RECORD,
                params![
                    tool,
                    to_sql(baseline_tokens),
                    to_sql(output_tokens),
                    to_sql(saved)
                ],
            )?;
            Ok(())
        })
    }

    /// Every ledger row, oldest day first; empty if no database exists yet.
    pub fn savings(&self) -> Result<Vec<SavingsRow>> {
        let rows = self.read(|conn| {
            let mut stmt = conn.prepare(SELECT)?;
            let rows = stmt
                .query_map([], row_from)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(rows)
        })?;
        Ok(rows.unwrap_or_default())
    }
}

fn row_from(row: &Row<'_>) -> rusqlite::Result<SavingsRow> {
    Ok(SavingsRow {
        day: row.get(0)?,
        tool: row.get(1)?,
        calls: count(row, 2)?,
        baseline_tokens: count(row, 3)?,
        output_tokens: count(row, 4)?,
        saved_tokens: count(row, 5)?,
    })
}

fn count(row: &Row<'_>, index: usize) -> rusqlite::Result<u64> {
    let value: i64 = row.get(index)?;
    Ok(u64::try_from(value).unwrap_or(0))
}

fn to_sql(tokens: usize) -> i64 {
    i64::try_from(tokens).unwrap_or(i64::MAX)
}
