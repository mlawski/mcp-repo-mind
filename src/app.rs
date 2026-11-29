//! Process-level entry point: builds the context and serves MCP on stdio.

use std::sync::Arc;
use std::time::Duration;

use crate::cli::Config;
use crate::context::AppContext;
use crate::error::{AppError, Result};
use crate::{log, log_info, mcp, tools};

/// Runs the MCP server on stdin/stdout until stdin is closed.
pub fn run(config: Config) -> Result<()> {
    log::set_max_level(config.log_level);
    let ctx = Arc::new(AppContext::new(config)?);
    ctx.index.warm_up();
    let registry = Arc::new(tools::build_registry(&ctx)?);
    log_info!(
        "serving {} tool(s) for {}",
        registry.len(),
        ctx.workspace.root().display()
    );

    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .map_err(|e| AppError::io("starting the async runtime", e))?;
    let stdin = tokio::io::BufReader::new(tokio::io::stdin());
    let result = runtime.block_on(mcp::server::serve(stdin, tokio::io::stdout(), registry));
    runtime.shutdown_timeout(Duration::from_secs(2));
    result.map_err(|e| AppError::io("stdio transport", e))
}
