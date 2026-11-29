mod common;

use mcp_repo_mind::cli::Config;
use mcp_repo_mind::context::AppContext;
use mcp_repo_mind::log::Level;
use tempfile::tempdir;

#[test]
fn default_database_lives_in_the_workspace_and_is_not_created_eagerly() {
    let dir = tempdir().unwrap();
    let ctx = common::context(dir.path());
    let expected = ctx
        .workspace
        .root()
        .join(".mcp-repo-mind")
        .join("learnings.db");
    assert_eq!(ctx.learnings.path(), expected);
    assert!(!dir.path().join(".mcp-repo-mind").exists());
}

#[test]
fn explicit_database_path_is_used_as_given() {
    let root = tempdir().unwrap();
    let elsewhere = tempdir().unwrap();
    let db = elsewhere.path().join("notes").join("team.db");
    let config = Config {
        root: root.path().to_path_buf(),
        db_path: Some(db.clone()),
        log_level: Level::Warn,
    };
    let ctx = AppContext::new(config).unwrap();
    assert_eq!(ctx.learnings.path(), db);
    assert!(!db.exists());
    assert!(!root.path().join(".mcp-repo-mind").exists());
}
