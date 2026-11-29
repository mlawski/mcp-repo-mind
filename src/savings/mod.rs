//! Estimated token savings: what tool results cost compared with reading whole files.

use crate::cli::GainOptions;
use crate::context::AppContext;
use crate::error::Result;

pub mod estimate;
pub mod meter;
pub mod report;

pub use estimate::{Estimate, covered_files, estimate_savings};
pub use meter::Metered;
pub use report::{Group, NOTHING_RECORDED, Totals, render_json, render_text, summarize};

/// Runs `mcp-repo-mind gain`: renders the ledger of the configured database.
/// Never creates the database.
pub fn gain(options: &GainOptions) -> Result<String> {
    let ctx = AppContext::new(options.config.clone())?;
    let rows = ctx.learnings.savings()?;
    let group = if options.daily {
        Group::Day
    } else {
        Group::Tool
    };
    Ok(if options.json {
        render_json(&rows, group)
    } else {
        render_text(&rows, group)
    })
}
