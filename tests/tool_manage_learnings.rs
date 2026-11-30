mod common;
mod git_fixture;

use std::sync::Arc;

use git_fixture::{commit_all, git, git_available, init_repo, write};
use mcp_repo_mind::context::AppContext;
use mcp_repo_mind::tools::{ToolError, build_registry};
use serde_json::{Value, json};
use tempfile::tempdir;

fn call(ctx: &Arc<AppContext>, args: Value) -> Result<String, ToolError> {
    common::call_tool(ctx, "manage_learnings", args)
}

/// Successful output with every date replaced by `DATE`.
fn ok(ctx: &Arc<AppContext>, args: Value) -> String {
    undated(&call(ctx, args).unwrap())
}

fn invalid(ctx: &Arc<AppContext>, args: Value) -> String {
    match call(ctx, args) {
        Err(ToolError::InvalidArgs(message)) => message,
        other => panic!("expected invalid arguments, got {other:?}"),
    }
}

/// Replaces every `YYYY-MM-DD` with `DATE`.
fn undated(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        if is_date(rest.as_bytes()) {
            out.push_str("DATE");
            rest = &rest[10..];
        } else {
            out.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    out
}

fn is_date(bytes: &[u8]) -> bool {
    bytes.len() >= 10
        && bytes[..10].iter().enumerate().all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            _ => b.is_ascii_digit(),
        })
}

fn store(ctx: &Arc<AppContext>, title: &str, body: &str) -> String {
    ok(
        ctx,
        json!({ "action": "store", "title": title, "body": body }),
    )
}

#[test]
fn listed_last_as_a_destructive_tool() {
    let dir = tempdir().unwrap();
    let ctx = common::context(dir.path());
    let registry = build_registry(&ctx).unwrap();
    assert_eq!(registry.len(), 8);
    assert_eq!(registry.names().last(), Some(&"manage_learnings"));
    let definition = registry.definitions().pop().unwrap();
    assert_eq!(definition["annotations"]["readOnlyHint"], false);
    assert_eq!(definition["annotations"]["destructiveHint"], true);
    assert_eq!(definition["annotations"]["idempotentHint"], false);
    assert_eq!(definition["inputSchema"]["required"], json!(["action"]));
    assert_eq!(
        definition["inputSchema"]["properties"]["kind"]["enum"],
        json!(["decision", "convention", "bug", "gotcha", "note"])
    );
}

#[test]
fn reads_never_create_the_database() {
    let dir = tempdir().unwrap();
    let ctx = common::context(dir.path());
    assert_eq!(
        ok(&ctx, json!({ "action": "query", "query": "cache" })),
        "No learnings stored yet. Record decisions, conventions, bugs and gotchas with action=store.\n"
    );
    assert_eq!(
        invalid(&ctx, json!({ "action": "query", "id": 3 })),
        "no learning with id 3"
    );
    assert_eq!(
        invalid(&ctx, json!({ "action": "delete", "id": 3 })),
        "no learning with id 3"
    );
    assert_eq!(
        invalid(&ctx, json!({ "action": "store", "id": 3, "title": "x" })),
        "no learning with id 3"
    );
    assert!(!dir.path().join(".mcp-repo-mind").exists());
}

#[test]
fn store_and_query_round_trip() {
    let dir = tempdir().unwrap();
    let ctx = common::context(dir.path());
    let stored = ok(
        &ctx,
        json!({
            "action": "store",
            "kind": "bug",
            "title": "Git child  inherited\nstdin",
            "body": "The git subprocess swallowed JSON-RPC messages.\r\n\r\nFix: set stdin to null.",
            "module": "src\\git\\",
            "symbol": "Git::run",
            "tags": ["Git", "#stdio, git"]
        }),
    );
    assert_eq!(stored, "Stored learning #1.\n");
    assert_eq!(
        store(
            &ctx,
            "Errors carry context",
            "Wrap io errors with AppError::io."
        ),
        "Stored learning #2.\n"
    );

    let full = "\
#1 [bug] Git child inherited stdin
  src/git | Git::run | tags: git, stdio | updated DATE
  The git subprocess swallowed JSON-RPC messages.

  Fix: set stdin to null.
";
    assert_eq!(ok(&ctx, json!({ "action": "query", "id": 1 })), full);
    assert_eq!(
        ok(&ctx, json!({ "action": "query", "query": "stdin" })),
        format!("1 learning (query 'stdin'):\n\n{full}")
    );
    assert_eq!(
        ok(
            &ctx,
            json!({ "action": "query", "module": "./src/git/run.rs", "symbol": "run" })
        ),
        format!("1 learning (module 'src/git/run.rs', symbol 'run'):\n\n{full}")
    );
    assert_eq!(
        ok(&ctx, json!({ "action": "query" })),
        format!(
            "2 learnings:\n\n#2 [note] Errors carry context\n  updated DATE\n  \
             Wrap io errors with AppError::io.\n\n{full}"
        )
    );
    assert_eq!(
        ok(&ctx, json!({ "action": "query", "kind": "convention" })),
        "No learnings match (kind convention).\n"
    );
    assert_eq!(
        ok(&ctx, json!({ "action": "query", "limit": 1 })),
        "2 learnings:\n\n#2 [note] Errors carry context\n  updated DATE\n  \
         Wrap io errors with AppError::io.\n\n... 1 more (raise limit or narrow the query)\n"
    );
}

#[test]
fn storing_the_same_title_refreshes_it() {
    let dir = tempdir().unwrap();
    let ctx = common::context(dir.path());
    store(&ctx, "Errors carry context", "v1");
    let again = ok(
        &ctx,
        json!({
            "action": "store",
            "kind": "convention",
            "title": "errors CARRY context",
            "body": "v2"
        }),
    );
    assert_eq!(
        again,
        "Updated learning #1: a valid learning with the same title, module and symbol already existed.\n"
    );
    assert_eq!(
        ok(&ctx, json!({ "action": "query", "id": 1 })),
        "#1 [convention] errors CARRY context\n  updated DATE\n  v2\n"
    );
    let elsewhere = ok(
        &ctx,
        json!({ "action": "store", "title": "Errors carry context", "body": "v3", "module": "src" }),
    );
    assert_eq!(elsewhere, "Stored learning #2.\n");
}

#[test]
fn editing_by_id() {
    let dir = tempdir().unwrap();
    let ctx = common::context(dir.path());
    ok(
        &ctx,
        json!({
            "action": "store",
            "title": "Rank cache",
            "body": "Keyed by generation.",
            "module": "src/rank",
            "symbol": "RankCache",
            "tags": ["perf"]
        }),
    );
    let edited = ok(
        &ctx,
        json!({
            "action": "store",
            "id": 1,
            "kind": "decision",
            "module": "",
            "symbol": "",
            "tags": []
        }),
    );
    assert_eq!(
        edited,
        "Updated learning #1:\n#1 [decision] Rank cache\n  updated DATE\n  Keyed by generation.\n"
    );
    assert_eq!(
        invalid(&ctx, json!({ "action": "store", "id": 1 })),
        "nothing to update: pass title, body, kind, module, symbol or tags"
    );
    assert_eq!(
        invalid(&ctx, json!({ "action": "store", "id": 1, "title": " " })),
        "title must not be empty"
    );
    assert_eq!(
        invalid(&ctx, json!({ "action": "store", "id": 9, "body": "x" })),
        "no learning with id 9"
    );
    assert_eq!(
        invalid(&ctx, json!({ "action": "store", "title": "No body" })),
        "action=store needs title and body (pass id to edit an existing learning)"
    );
}

#[test]
fn delete_invalidates_and_keeps_history() {
    let dir = tempdir().unwrap();
    let ctx = common::context(dir.path());
    store(&ctx, "A", "a");
    store(&ctx, "B", "b");

    assert_eq!(
        ok(
            &ctx,
            json!({ "action": "delete", "id": 1, "reason": "fixed in v2" })
        ),
        "Invalidated learning #1: A\n"
    );
    assert_eq!(
        ok(
            &ctx,
            json!({ "action": "delete", "id": 1, "reason": "other" })
        ),
        "Learning #1 was already invalidated on DATE: fixed in v2\n"
    );
    assert_eq!(
        ok(&ctx, json!({ "action": "query" })),
        "1 learning:\n\n#2 [note] B\n  updated DATE\n  b\n"
    );
    assert_eq!(
        ok(
            &ctx,
            json!({ "action": "query", "include_invalidated": true })
        ),
        "2 learnings (including invalidated):\n\n#2 [note] B\n  updated DATE\n  b\n\n\
         #1 [note] A (INVALIDATED DATE: fixed in v2)\n  updated DATE\n  a\n"
    );
    let edit = invalid(&ctx, json!({ "action": "store", "id": 1, "body": "new" }));
    assert!(
        edit.starts_with("learning #1 was invalidated on ")
            && edit.ends_with("; store a new learning instead"),
        "{edit}"
    );

    assert_eq!(
        ok(&ctx, json!({ "action": "delete", "id": 2 })),
        "Invalidated learning #2: B\n"
    );
    assert_eq!(
        ok(&ctx, json!({ "action": "query" })),
        "No valid learnings; 2 invalidated (pass include_invalidated=true to see them).\n"
    );
    assert_eq!(
        ok(&ctx, json!({ "action": "query", "id": 2 })),
        "#2 [note] B (INVALIDATED DATE: no reason given)\n  updated DATE\n  b\n"
    );
}

#[test]
fn long_bodies_are_previewed_in_lists() {
    let dir = tempdir().unwrap();
    let ctx = common::context(dir.path());
    let body = "word ".repeat(100);
    store(&ctx, "Long", body.trim());

    let listed = ok(&ctx, json!({ "action": "query" }));
    let shown = "word ".repeat(60);
    assert!(
        listed.ends_with(&format!(
            "\n  {}\n  ... 200 more characters (action=query id=1)\n",
            shown.trim_end()
        )),
        "{listed}"
    );
    let full = ok(&ctx, json!({ "action": "query", "id": 1 }));
    assert!(full.ends_with(&format!("  {}\n", body.trim())), "{full}");
    assert!(!full.contains("more characters"), "{full}");
}

#[test]
fn invalid_arguments_are_reported() {
    let dir = tempdir().unwrap();
    let ctx = common::context(dir.path());
    store(&ctx, "A", "a");

    assert_eq!(invalid(&ctx, json!({})), "missing field `action`");
    let action = invalid(&ctx, json!({ "action": "forget" }));
    assert!(action.starts_with("unknown variant `forget`"), "{action}");
    let field = invalid(&ctx, json!({ "action": "query", "reason": "x" }));
    assert!(field.starts_with("unknown field `reason`"), "{field}");
    assert_eq!(
        invalid(&ctx, json!({ "action": "delete" })),
        "missing field `id`"
    );
    let kind = invalid(&ctx, json!({ "action": "query", "kind": "idea" }));
    assert!(kind.starts_with("unknown variant `idea`"), "{kind}");
    assert_eq!(
        invalid(&ctx, json!({ "action": "query", "query": "--- ???" })),
        "query '--- ???' contains no searchable words"
    );
    assert_eq!(
        invalid(
            &ctx,
            json!({ "action": "store", "title": "t", "body": "b", "module": "../outside" })
        ),
        "path '../outside' is outside the workspace; use a path relative to the repository root"
    );
    let tags: Vec<String> = (0..11).map(|i| format!("t{i}")).collect();
    assert_eq!(
        invalid(
            &ctx,
            json!({ "action": "store", "title": "t", "body": "b", "tags": tags })
        ),
        "at most 10 tags are allowed, got 11"
    );
}

#[test]
fn the_database_stays_out_of_git() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    write(repo.path(), &[("src/lib.rs", "pub fn a() {}\n")]);
    commit_all(repo.path(), "initial");
    let ctx = common::context(repo.path());

    assert_eq!(store(&ctx, "A", "a"), "Stored learning #1.\n");
    assert!(repo.path().join(".mcp-repo-mind/learnings.db").exists());
    assert_eq!(git(repo.path(), &["status", "--porcelain"]).trim(), "");
    assert_eq!(
        common::call_tool(&ctx, "get_git_context", json!({})).unwrap(),
        "No uncommitted changes.\n"
    );
}
