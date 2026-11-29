//! The `mcp-repo-mind gain` report: ledger rows summed per tool or per day.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::memory::SavingsRow;

/// The text report of an empty ledger.
pub const NOTHING_RECORDED: &str = "No token savings recorded yet. They are counted when \
     get_repo_map, get_file_skeleton, read_symbol_source or find_references answer a request.\n";

const TOTAL: &str = "Total";

/// What the report rows are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Tool,
    Day,
}

impl Group {
    /// Column heading in the text report.
    pub fn title(self) -> &'static str {
        match self {
            Group::Tool => "Tool",
            Group::Day => "Day",
        }
    }

    /// Lower-case name used in the report heading and in JSON.
    pub fn key(self) -> &'static str {
        match self {
            Group::Tool => "tool",
            Group::Day => "day",
        }
    }

    fn of(self, row: &SavingsRow) -> &str {
        match self {
            Group::Tool => &row.tool,
            Group::Day => &row.day,
        }
    }
}

/// Sums of a group of ledger rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub calls: u64,
    pub baseline_tokens: u64,
    pub output_tokens: u64,
    pub saved_tokens: u64,
}

impl Totals {
    fn add(&mut self, row: &SavingsRow) {
        self.calls = self.calls.saturating_add(row.calls);
        self.baseline_tokens = self.baseline_tokens.saturating_add(row.baseline_tokens);
        self.output_tokens = self.output_tokens.saturating_add(row.output_tokens);
        self.saved_tokens = self.saved_tokens.saturating_add(row.saved_tokens);
    }

    /// Saved share of the baseline in tenths of a percent, rounded half up and
    /// capped at 1000; 0 without a baseline.
    pub fn saved_permille(&self) -> u64 {
        if self.baseline_tokens == 0 {
            return 0;
        }
        let baseline = u128::from(self.baseline_tokens);
        let permille = (u128::from(self.saved_tokens) * 1000 + baseline / 2) / baseline;
        u64::try_from(permille.min(1000)).unwrap_or(1000)
    }
}

/// Rows summed per group, in report order, and the grand total.
pub fn summarize(rows: &[SavingsRow], group: Group) -> (Vec<(String, Totals)>, Totals) {
    let mut sums: BTreeMap<&str, Totals> = BTreeMap::new();
    let mut total = Totals::default();
    for row in rows {
        sums.entry(group.of(row)).or_default().add(row);
        total.add(row);
    }
    let mut groups: Vec<(String, Totals)> = sums
        .into_iter()
        .map(|(name, totals)| (name.to_string(), totals))
        .collect();
    if group == Group::Tool {
        groups.sort_by(|a, b| {
            b.1.saved_tokens
                .cmp(&a.1.saved_tokens)
                .then_with(|| a.0.cmp(&b.0))
        });
    }
    (groups, total)
}

/// Aligned text table, or `NOTHING_RECORDED` for an empty ledger.
pub fn render_text(rows: &[SavingsRow], group: Group) -> String {
    if rows.is_empty() {
        return NOTHING_RECORDED.to_string();
    }
    let (groups, total) = summarize(rows, group);
    let width = groups
        .iter()
        .map(|(name, _)| name.len())
        .chain([group.title().len(), TOTAL.len()])
        .max()
        .unwrap_or(0);
    let mut out = format!(
        "Estimated token savings by {}, compared with reading the covered files whole:\n",
        group.key()
    );
    out.push_str(&format!(
        "{:<width$}  {:>6}  {:>10}  {:>10}  {:>10}  {:>6}\n",
        group.title(),
        "Calls",
        "Baseline",
        "Output",
        "Saved",
        "Saved%"
    ));
    for (name, totals) in &groups {
        out.push_str(&text_row(name, totals, width));
    }
    out.push_str(&text_row(TOTAL, &total, width));
    out
}

/// Pretty-printed JSON with one entry per group and the total.
pub fn render_json(rows: &[SavingsRow], group: Group) -> String {
    let (groups, total) = summarize(rows, group);
    let entries: Vec<Value> = groups
        .iter()
        .map(|(name, totals)| {
            let mut entry = json_totals(totals);
            entry["name"] = Value::from(name.as_str());
            entry
        })
        .collect();
    let report = json!({
        "group": group.key(),
        "rows": entries,
        "total": json_totals(&total),
    });
    format!("{report:#}\n")
}

fn text_row(name: &str, totals: &Totals, width: usize) -> String {
    format!(
        "{:<width$}  {:>6}  {:>10}  {:>10}  {:>10}  {:>6}\n",
        name,
        totals.calls,
        totals.baseline_tokens,
        totals.output_tokens,
        totals.saved_tokens,
        percent(totals.saved_permille())
    )
}

fn json_totals(totals: &Totals) -> Value {
    json!({
        "calls": totals.calls,
        "baseline_tokens": totals.baseline_tokens,
        "output_tokens": totals.output_tokens,
        "saved_tokens": totals.saved_tokens,
        "saved_percent": f64::from(u32::try_from(totals.saved_permille()).unwrap_or(1000)) / 10.0,
    })
}

fn percent(permille: u64) -> String {
    format!("{}.{}%", permille / 10, permille % 10)
}
