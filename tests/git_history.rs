mod git_fixture;

use std::path::Path;

use git_fixture::{commit_all, git, git_available, init_repo, short_id, write};
use mcp_repo_mind::git::{ChangeSet, Commit, Git, commit_changes, recent_commits};
use mcp_repo_mind::render::line_label;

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

fn describe(set: &ChangeSet) -> Vec<String> {
    set.files
        .iter()
        .map(|change| {
            let diff = &change.diff;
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
                "{} {} +{} -{}: {}",
                diff.status.code(),
                diff.path,
                diff.added_lines(),
                diff.removed_lines(),
                symbols.join(", ")
            )
        })
        .collect()
}

fn subjects(commits: &[Commit]) -> Vec<&str> {
    commits.iter().map(|c| c.subject.as_str()).collect()
}

/// Three commits: `initial` (src/lib.rs), `second` (edits lib.rs, adds notes.md), `third` (other/z.py).
fn history_repo() -> tempfile::TempDir {
    let repo = init_repo();
    let root = repo.path();
    write(root, &[("src/lib.rs", LIB_V1)]);
    commit_all(root, "initial");
    write(root, &[("src/lib.rs", LIB_V2), ("notes.md", "note\n")]);
    commit_all(root, "second");
    write(root, &[("other/z.py", "def z():\n    pass\n")]);
    commit_all(root, "third");
    repo
}

fn changes_of(root: &Path, commit: &Commit) -> Vec<String> {
    describe(&commit_changes(&Git::new(root), commit, "", 50).unwrap())
}

#[test]
fn commits_come_newest_first_with_their_fields() {
    if !git_available() {
        return;
    }
    let repo = history_repo();
    let git = Git::new(repo.path());
    let commits = recent_commits(&git, 10, "").unwrap();
    assert_eq!(subjects(&commits), vec!["third", "second", "initial"]);
    let newest = &commits[0];
    assert_eq!(newest.short_id, short_id(repo.path(), "HEAD"));
    assert_eq!(newest.date, "2024-05-01");
    assert_eq!(newest.author, "Test User");
    assert_eq!(newest.parents, vec![commits[1].id.clone()]);
    assert!(commits[2].parents.is_empty());
    assert!(!newest.is_merge());

    assert_eq!(
        subjects(&recent_commits(&git, 2, "").unwrap()),
        vec!["third", "second"]
    );
    assert_eq!(
        subjects(&recent_commits(&git, 10, "src").unwrap()),
        vec!["second", "initial"]
    );
}

#[test]
fn root_and_follow_up_commits_map_to_symbols() {
    if !git_available() {
        return;
    }
    let repo = history_repo();
    let commits = recent_commits(&Git::new(repo.path()), 10, "").unwrap();
    assert_eq!(
        changes_of(repo.path(), &commits[2]),
        vec!["A src/lib.rs +7 -0: added function keep L1-3, added function change L5-7"]
    );
    assert_eq!(
        changes_of(repo.path(), &commits[1]),
        vec![
            "A notes.md +1 -0: ",
            "M src/lib.rs +3 -1: modified function change L5-7, added function fresh L9",
        ]
    );
    let scoped = commit_changes(&Git::new(repo.path()), &commits[1], "src", 50).unwrap();
    assert_eq!(scoped.total_files, 1);
    let limited = commit_changes(&Git::new(repo.path()), &commits[1], "", 1).unwrap();
    assert_eq!((limited.files.len(), limited.total_files), (1, 2));
}

#[test]
fn merges_are_diffed_against_their_first_parent() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    let root = repo.path();
    write(root, &[("base.py", "def base():\n    pass\n")]);
    commit_all(root, "base");
    git(root, &["checkout", "-q", "-b", "feature"]);
    write(root, &[("feature.py", "def feature():\n    pass\n")]);
    commit_all(root, "feature work");
    git(root, &["checkout", "-q", "main"]);
    write(root, &[("main.py", "def main():\n    pass\n")]);
    commit_all(root, "main work");
    git(
        root,
        &[
            "merge",
            "-q",
            "--no-ff",
            "--no-verify",
            "-m",
            "merge feature",
            "feature",
        ],
    );

    let commits = recent_commits(&Git::new(root), 1, "").unwrap();
    assert_eq!(subjects(&commits), vec!["merge feature"]);
    assert!(commits[0].is_merge());
    assert_eq!(
        changes_of(root, &commits[0]),
        vec!["A feature.py +2 -0: added function feature L1-2"]
    );
}

#[test]
fn empty_repositories_have_no_history() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    assert!(
        recent_commits(&Git::new(repo.path()), 3, "")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn subdirectory_roots_see_only_their_commits_and_paths() {
    if !git_available() {
        return;
    }
    let repo = history_repo();
    let other = repo.path().join("other");
    let commits = recent_commits(&Git::new(&other), 10, "").unwrap();
    assert_eq!(subjects(&commits), vec!["third"]);
    assert_eq!(
        changes_of(&other, &commits[0]),
        vec!["A z.py +2 -0: added function z L1-2"]
    );
}
