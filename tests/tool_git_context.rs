mod common;
mod git_fixture;

use std::fs;
use std::path::Path;

use git_fixture::{commit_all, git, git_available, init_repo, short_id, write};
use mcp_repo_mind::tools::ToolError;
use serde_json::{Value, json};

const LIB_V1: &str = "\
pub fn keep() -> u32 {
    1
}

pub fn change() -> u32 {
    2
}
";

const LIB_V2: &str = "\
pub fn keep() -> u32 {
    1
}

pub fn change() -> u32 {
    20
}

pub fn fresh() {}
";

fn call(root: &Path, args: Value) -> Result<String, ToolError> {
    common::call_tool(&common::context(root), "get_git_context", args)
}

/// `initial` adds src/lib.rs and old.py; `second` edits lib.rs and deletes old.py;
/// the working tree then edits `keep` and adds an untracked todo.py.
fn repo() -> tempfile::TempDir {
    let repo = init_repo();
    let root = repo.path();
    write(
        root,
        &[("src/lib.rs", LIB_V1), ("old.py", "def old():\n    pass\n")],
    );
    commit_all(root, "initial");
    write(root, &[("src/lib.rs", LIB_V2)]);
    fs::remove_file(root.join("old.py")).unwrap();
    commit_all(root, "second");
    write(
        root,
        &[
            ("src/lib.rs", &LIB_V2.replace("    1\n", "    10\n")),
            ("todo.py", "def todo():\n    pass\n"),
        ],
    );
    repo
}

#[test]
fn uncommitted_changes_list_files_and_symbols() {
    if !git_available() {
        return;
    }
    let repo = repo();
    let expected = "\
Uncommitted changes vs HEAD: 2 files
M src/lib.rs +1 -1
  modified function keep L1-3
? todo.py +2 -0
  added function todo L1-2
";
    assert_eq!(call(repo.path(), json!({})).unwrap(), expected);
    assert_eq!(
        call(repo.path(), json!({ "mode": "uncommitted" })).unwrap(),
        expected
    );
    assert_eq!(
        call(repo.path(), json!({ "path": "src" })).unwrap(),
        "Uncommitted changes under 'src' vs HEAD: 1 file\nM src/lib.rs +1 -1\n  modified function keep L1-3\n"
    );
}

#[test]
fn recent_commits_are_mapped_to_symbols() {
    if !git_available() {
        return;
    }
    let repo = repo();
    let (second, initial) = (
        short_id(repo.path(), "HEAD"),
        short_id(repo.path(), "HEAD~1"),
    );
    let expected = format!(
        "\
Last 2 commits:
{second} 2024-05-01 Test User: second
  D old.py +0 -2
    removed function old
  M src/lib.rs +3 -1
    modified function change L5-7
    added function fresh L9
{initial} 2024-05-01 Test User: initial
  A old.py +2 -0
    added function old L1-2
  A src/lib.rs +7 -0
    added function keep L1-3
    added function change L5-7
"
    );
    assert_eq!(
        call(repo.path(), json!({ "mode": "recent", "commits": 5 })).unwrap(),
        expected
    );
    assert_eq!(
        call(repo.path(), json!({ "commits": 1 })).unwrap(),
        expected
            .split(&initial)
            .next()
            .unwrap()
            .replace("Last 2 commits", "Last 1 commit")
    );
    let deleted_path = call(repo.path(), json!({ "mode": "recent", "path": "old.py" })).unwrap();
    assert!(
        deleted_path.starts_with("Last 2 commits under 'old.py':\n"),
        "{deleted_path}"
    );
    assert!(!deleted_path.contains("src/lib.rs"), "{deleted_path}");
}

#[test]
fn renames_and_the_symbol_cap() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    let root = repo.path();
    write(root, &[("a.py", "def a():\n    pass\n")]);
    commit_all(root, "initial");
    git(root, &["mv", "a.py", "b.py"]);
    let many: String = (0..22).map(|i| format!("def f{i:02}(): pass\n")).collect();
    write(root, &[("many.py", &many)]);

    let out = call(root, json!({})).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "Uncommitted changes vs HEAD: 2 files");
    assert_eq!(lines[1], "R a.py -> b.py +0 -0");
    assert_eq!(lines[2], "? many.py +22 -0");
    assert_eq!(lines[3], "  added function f00 L1");
    assert_eq!(lines[22], "  added function f19 L20");
    assert_eq!(lines[23], "  ... 2 more symbols");
    assert_eq!(lines.len(), 24);
}

#[test]
fn clean_trees_and_empty_repositories() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    assert_eq!(
        call(repo.path(), json!({ "mode": "recent" })).unwrap(),
        "No commits yet.\n"
    );
    write(repo.path(), &[("a.py", "def a():\n    pass\n")]);
    assert_eq!(
        call(repo.path(), json!({})).unwrap(),
        "Uncommitted changes (no commits yet): 1 file\n? a.py +2 -0\n  added function a L1-2\n"
    );
    commit_all(repo.path(), "initial");
    assert_eq!(
        call(repo.path(), json!({})).unwrap(),
        "No uncommitted changes.\n"
    );
    assert_eq!(
        call(repo.path(), json!({ "path": "missing" })).unwrap(),
        "No uncommitted changes under 'missing'.\n"
    );
    assert_eq!(
        call(repo.path(), json!({ "mode": "recent", "path": "missing" })).unwrap(),
        "No commits touch 'missing'.\n"
    );
}

#[test]
fn failures_and_bad_arguments() {
    if !git_available() {
        return;
    }
    let plain = tempfile::tempdir().unwrap();
    let inside_some_repo = std::process::Command::new("git")
        .arg("-C")
        .arg(plain.path())
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .is_ok_and(|output| output.status.success());
    if !inside_some_repo {
        match call(plain.path(), json!({})) {
            Err(ToolError::Failed(message)) => {
                assert!(message.contains("not inside a git repository"), "{message}")
            }
            other => panic!("expected a failure, got {other:?}"),
        }
    }

    let repo = init_repo();
    for args in [
        json!({ "mode": "everything" }),
        json!({ "commits": "three" }),
        json!({ "path": "../outside" }),
        json!({ "branch": "main" }),
    ] {
        let result = call(repo.path(), args.clone());
        assert!(
            matches!(result, Err(ToolError::InvalidArgs(_))),
            "{args}: {result:?}"
        );
    }
}
