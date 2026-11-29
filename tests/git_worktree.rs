mod git_fixture;

use std::fs;
use std::path::Path;

use git_fixture::{commit_all, git, git_available, init_repo, write};
use mcp_repo_mind::git::{ChangeSet, Git, worktree_changes};
use mcp_repo_mind::render::line_label;
use mcp_repo_mind::workspace::Workspace;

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

fn changes(root: &Path, scope: &str, limit: usize) -> ChangeSet {
    let workspace = Workspace::open(root).expect("workspace");
    let git = Git::new(workspace.root());
    worktree_changes(&git, &workspace, scope, limit).expect("changes")
}

fn describe(set: &ChangeSet) -> Vec<String> {
    set.files
        .iter()
        .map(|change| {
            let diff = &change.diff;
            let counts = if diff.binary {
                " binary".to_string()
            } else {
                format!(" +{} -{}", diff.added_lines(), diff.removed_lines())
            };
            let symbols: Vec<String> = change
                .symbols
                .iter()
                .map(|s| {
                    let lines = s.span.map(|span| format!(" {}", line_label(&span)));
                    format!(
                        "{} {} {}{}",
                        s.change.name(),
                        s.kind.name(),
                        s.qualified,
                        lines.unwrap_or_default()
                    )
                })
                .collect();
            format!(
                "{} {}{counts}: {}",
                diff.status.code(),
                diff.path,
                symbols.join(", ")
            )
        })
        .collect()
}

#[test]
fn modified_deleted_and_untracked_files() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    let root = repo.path();
    write(
        root,
        &[
            ("src/lib.rs", LIB_V1),
            ("old.py", "def old():\n    pass\n"),
            ("README.md", "# Demo\n"),
        ],
    );
    commit_all(root, "initial");

    write(
        root,
        &[
            ("src/lib.rs", LIB_V2),
            ("README.md", "# Demo\n\nMore.\n"),
            ("notes/todo.py", "def todo():\n    pass\n"),
        ],
    );
    fs::remove_file(root.join("old.py")).unwrap();
    fs::write(root.join("blob.bin"), b"\x00\x01\x02binary").unwrap();

    let set = changes(root, "", 50);
    assert_eq!(set.total_files, 5);
    assert_eq!(
        describe(&set),
        vec![
            "M README.md +2 -0: ",
            "D old.py +0 -2: removed function old",
            "M src/lib.rs +3 -1: modified function change L5-7, added function fresh L9",
            "? blob.bin binary: ",
            "? notes/todo.py +2 -0: added function todo L1-2",
        ]
    );
}

#[test]
fn before_the_first_commit_staged_files_are_added() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    let root = repo.path();
    write(
        root,
        &[
            ("src/a.py", "def a():\n    pass\n"),
            ("b.py", "def b(): pass\n"),
        ],
    );
    git(root, &["add", "src/a.py"]);
    assert_eq!(
        describe(&changes(root, "", 50)),
        vec![
            "A src/a.py +2 -0: added function a L1-2",
            "? b.py +1 -0: added function b L1"
        ]
    );
}

#[test]
fn subdirectory_roots_and_scopes_see_only_their_files() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    let root = repo.path();
    write(
        root,
        &[
            ("app/x.py", "def x():\n    return 1\n"),
            ("lib/y.py", "def y():\n    return 1\n"),
        ],
    );
    commit_all(root, "initial");
    write(
        root,
        &[
            ("app/x.py", "def x():\n    return 2\n"),
            ("lib/y.py", "def y():\n    return 2\n"),
        ],
    );

    assert_eq!(
        describe(&changes(&root.join("app"), "", 50)),
        vec!["M x.py +1 -1: modified function x L1-2"]
    );
    assert_eq!(
        describe(&changes(root, "lib", 50)),
        vec!["M lib/y.py +1 -1: modified function y L1-2"]
    );
}

#[test]
fn limit_caps_parsed_files_but_not_the_total() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    let root = repo.path();
    write(root, &[("keep.txt", "x\n")]);
    commit_all(root, "initial");
    write(
        root,
        &[
            ("a.py", "a = 1\n"),
            ("b.py", "b = 1\n"),
            ("c.py", "c = 1\n"),
        ],
    );

    let set = changes(root, "", 2);
    assert_eq!(set.total_files, 3);
    assert_eq!(describe(&set), vec!["? a.py +1 -0: ", "? b.py +1 -0: "]);
}

#[test]
fn a_clean_tree_has_no_changes() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    write(repo.path(), &[("a.py", "def a():\n    pass\n")]);
    commit_all(repo.path(), "initial");
    let set = changes(repo.path(), "", 50);
    assert_eq!(set.total_files, 0);
    assert!(set.files.is_empty());
}
