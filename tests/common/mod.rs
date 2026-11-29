//! Helpers shared by integration tests; include with `mod common;`.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mcp_repo_mind::cli::Config;
use mcp_repo_mind::context::AppContext;
use mcp_repo_mind::index::{FileIndex, Index};
use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::log::Level;
use mcp_repo_mind::parse::parse_source;
use mcp_repo_mind::tools::ToolError;
use mcp_repo_mind::tools::build_registry;
use mcp_repo_mind::workspace::SourceFile;
use serde_json::Value;

/// Builds an in-memory index (generation 1) from `(relative path, source)` pairs.
pub fn index_of(files: &[(&str, &str)]) -> Index {
    let entries = files
        .iter()
        .map(|&(rel, source)| {
            let lang = Lang::from_path(Path::new(rel)).expect("supported extension");
            let file = SourceFile {
                rel: rel.to_string(),
                abs: PathBuf::from(rel),
                lang,
                size: source.len() as u64,
                mtime: None,
            };
            Arc::new(FileIndex::new(
                &file,
                parse_source(lang, source).expect("parses"),
            ))
        })
        .collect();
    Index::new(entries, false, 0, 1)
}

/// Writes `(relative path, contents)` pairs below `root`, creating directories.
pub fn write_tree(root: &Path, files: &[(&str, &str)]) {
    for &(rel, contents) in files {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().expect("has parent")).expect("mkdir");
        fs::write(path, contents).expect("write");
    }
}

/// Opens an `AppContext` on `root` with the default learnings database location.
pub fn context(root: &Path) -> Arc<AppContext> {
    let config = Config {
        root: root.to_path_buf(),
        db_path: None,
        log_level: Level::Warn,
    };
    Arc::new(AppContext::new(config).expect("context"))
}

/// Calls a tool by its public name through the registry, like the server does.
pub fn call_tool(ctx: &Arc<AppContext>, name: &str, args: Value) -> Result<String, ToolError> {
    let registry = build_registry(ctx).expect("registry");
    let tool = registry
        .get(name)
        .unwrap_or_else(|| panic!("tool '{name}' is not registered"));
    tool.call(args)
}
