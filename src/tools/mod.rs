//! MCP tools exposed by the server.

pub mod args;
pub mod file_skeleton;
pub mod fuzzy;
pub mod git_context;
pub mod learnings;
pub mod read_symbol;
pub mod references;
pub mod registry;
pub mod repo_map;
pub mod search;
pub mod shared;
pub mod text_search;

pub use registry::{Behavior, Tool, ToolError, ToolRegistry, ToolSpec};

use std::sync::Arc;

use crate::context::AppContext;
use crate::error::Result;
use crate::savings::Metered;

/// Builds the registry with every tool, in the order `tools/list` shows them.
///
/// Tools whose answers replace reading whole files record their estimated
/// token savings (see `crate::savings`).
pub fn build_registry(ctx: &Arc<AppContext>) -> Result<ToolRegistry> {
    let mut registry = ToolRegistry::new();
    registry.register(metered(repo_map::RepoMapTool::new(Arc::clone(ctx)), ctx))?;
    registry.register(metered(
        file_skeleton::FileSkeletonTool::new(Arc::clone(ctx)),
        ctx,
    ))?;
    registry.register(metered(
        read_symbol::ReadSymbolTool::new(Arc::clone(ctx)),
        ctx,
    ))?;
    registry.register(metered(
        references::FindReferencesTool::new(Arc::clone(ctx)),
        ctx,
    ))?;
    registry.register(git_context::GitContextTool::new(Arc::clone(ctx)))?;
    registry.register(search::SearchSymbolsTool::new(Arc::clone(ctx)))?;
    registry.register(text_search::TextSearchTool::new(Arc::clone(ctx)))?;
    registry.register(learnings::LearningsTool::new(Arc::clone(ctx)))?;
    Ok(registry)
}

fn metered<T: Tool>(tool: T, ctx: &Arc<AppContext>) -> Metered<T> {
    Metered::new(tool, Arc::clone(ctx))
}
