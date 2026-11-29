//! Shared application state handed to every tool.

use std::sync::Arc;

use crate::cli::Config;
use crate::error::Result;
use crate::index::IndexManager;
use crate::memory::LearningStore;
use crate::rank::RankCache;
use crate::workspace::{WalkOptions, Workspace};

/// Long-lived state shared by all tools (wrapped in an `Arc`).
pub struct AppContext {
    pub config: Config,
    pub workspace: Workspace,
    pub index: Arc<IndexManager>,
    pub ranks: RankCache,
    /// Project learnings; the database is created on the first write.
    pub learnings: LearningStore,
}

impl AppContext {
    /// Opens the workspace root; fails if it is missing or not a directory.
    /// The index is built lazily (or by `IndexManager::warm_up`).
    pub fn new(config: Config) -> Result<Self> {
        let workspace = Workspace::open(&config.root)?;
        let index = Arc::new(IndexManager::new(workspace.clone(), WalkOptions::default()));
        let learnings = match &config.db_path {
            Some(path) => LearningStore::new(path.clone()),
            None => LearningStore::in_workspace(workspace.root()),
        };
        Ok(AppContext {
            config,
            workspace,
            index,
            ranks: RankCache::new(),
            learnings,
        })
    }
}
