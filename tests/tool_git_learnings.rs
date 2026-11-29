mod common;
mod git_fixture;

use std::sync::Arc;

use git_fixture::{commit_all, git, git_available, init_repo, short_id, write};
use mcp_repo_mind::context::AppContext;
use mcp_repo_mind::memory::{Kind, NewLearning};
use mcp_repo_mind::tools::git_context::{LEARNINGS_HEADING, MAX_LEARNINGS};
use serde_json::{Value, json};

const LIB: &str = "\
pub fn helper() -> u32 {
    1
}

pub fn entry() -> u32 {
    helper() + 1
}
";

fn call(ctx: &Arc<AppContext>, args: Value) -> String {
    common::call_tool(ctx, "get_git_context", args).unwrap()
}

fn learn(
    ctx: &AppContext,
    kind: Kind,
    title: &str,
    module: Option<&str>,
    symbol: Option<&str>,
) -> i64 {
    let new = NewLearning {
        kind,
        title: title.to_string(),
        body: "body".to_string(),
        module: module.map(String::from),
        symbol: symbol.map(String::from),
        tags: Vec::new(),
    };
    ctx.learnings.store(&new).unwrap().id
}

/// A committed `src/lib.rs` and `docs/guide.md`; the working tree edits `helper`.
fn repo() -> tempfile::TempDir {
    let repo = init_repo();
    write(
        repo.path(),
        &[("src/lib.rs", LIB), ("docs/guide.md", "# Guide\n")],
    );
    commit_all(repo.path(), "initial");
    write(
        repo.path(),
        &[("src/lib.rs", &LIB.replace("    1\n", "    10\n"))],
    );
    repo
}

/// Learnings #1 and #2 are about `helper` in src; #3 to #7 are not.
fn store_learnings(ctx: &AppContext) {
    learn(
        ctx,
        Kind::Gotcha,
        "helper must stay pure",
        None,
        Some("helper"),
    );
    learn(
        ctx,
        Kind::Convention,
        "Keep src free of I/O",
        Some("src"),
        None,
    );
    learn(ctx, Kind::Note, "Guide style", Some("docs"), None);
    learn(ctx, Kind::Note, "entry is public API", None, Some("entry"));
    learn(
        ctx,
        Kind::Note,
        "helper in the docs",
        Some("docs"),
        Some("helper"),
    );
    learn(ctx, Kind::Note, "Unanchored", None, None);
    let gone = learn(ctx, Kind::Bug, "Old src bug", Some("src/lib.rs"), None);
    ctx.learnings.invalidate(gone, "fixed").unwrap();
}

fn section(lines: &[&str]) -> String {
    let mut out = format!("\n{LEARNINGS_HEADING}\n");
    for line in lines {
        out.push_str(&format!("  {line}\n"));
    }
    out
}

#[test]
fn uncommitted_changes_list_related_learnings() {
    if !git_available() {
        return;
    }
    let repo = repo();
    let ctx = common::context(repo.path());
    store_learnings(&ctx);
    let expected = format!(
        "Uncommitted changes vs HEAD: 1 file\nM src/lib.rs +1 -1\n  modified function helper L1-3\n{}",
        section(&[
            "#2 [convention] Keep src free of I/O (module src)",
            "#1 [gotcha] helper must stay pure (symbol helper)",
        ])
    );
    assert_eq!(call(&ctx, json!({})), expected);
    assert_eq!(
        call(&ctx, json!({ "path": "docs" })),
        "No uncommitted changes under 'docs'.\n"
    );
}

#[test]
fn recent_commits_list_related_learnings() {
    if !git_available() {
        return;
    }
    let repo = repo();
    commit_all(repo.path(), "tune helper");
    let ctx = common::context(repo.path());
    store_learnings(&ctx);
    assert_eq!(call(&ctx, json!({})), "No uncommitted changes.\n");

    let head = short_id(repo.path(), "HEAD");
    let expected = format!(
        "Last 1 commit:\n{head} 2024-05-01 Test User: tune helper\n  M src/lib.rs +1 -1\n    modified function helper L1-3\n{}",
        section(&[
            "#2 [convention] Keep src free of I/O (module src)",
            "#1 [gotcha] helper must stay pure (symbol helper)",
        ])
    );
    assert_eq!(call(&ctx, json!({ "commits": 1 })), expected);

    let both = call(&ctx, json!({ "commits": 2 }));
    assert!(
        both.ends_with(&section(&[
            "#4 [note] entry is public API (symbol entry)",
            "#3 [note] Guide style (module docs)",
            "#2 [convention] Keep src free of I/O (module src)",
            "#1 [gotcha] helper must stay pure (symbol helper)",
        ])),
        "{both}"
    );
}

#[test]
fn renamed_files_list_learnings_about_the_old_path() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    let root = repo.path();
    write(root, &[("src/old.py", "def parse():\n    pass\n")]);
    commit_all(root, "initial");
    git(root, &["mv", "src/old.py", "src/new.py"]);
    let ctx = common::context(root);
    learn(
        &ctx,
        Kind::Gotcha,
        "parse is slow",
        Some("src/old.py"),
        Some("parse"),
    );
    learn(&ctx, Kind::Note, "Elsewhere", Some("lib"), None);

    assert_eq!(
        call(&ctx, json!({})),
        format!(
            "Uncommitted changes vs HEAD: 1 file\nR src/old.py -> src/new.py +0 -0\n{}",
            section(&["#1 [gotcha] parse is slow (module src/old.py, symbol parse)"])
        )
    );
}

#[test]
fn the_list_is_capped() {
    if !git_available() {
        return;
    }
    let repo = repo();
    let ctx = common::context(repo.path());
    let total = MAX_LEARNINGS + 2;
    for i in 1..=total {
        learn(
            &ctx,
            Kind::Note,
            &format!("Learning {i:02}"),
            Some("src"),
            None,
        );
    }
    let mut lines: Vec<String> = (3..=total)
        .rev()
        .map(|i| format!("#{i} [note] Learning {i:02} (module src)"))
        .collect();
    lines.push("... 2 more (manage_learnings action=query with module or symbol)".to_string());
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();

    let out = call(&ctx, json!({}));
    assert!(out.ends_with(&section(&lines)), "{out}");
    assert_eq!(
        git(repo.path(), &["status", "--porcelain"]).trim(),
        "M src/lib.rs"
    );
}
