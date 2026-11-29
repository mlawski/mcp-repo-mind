mod git_fixture;

use git_fixture::{commit_all, git_available, init_repo, write};
use mcp_repo_mind::error::AppError;
use mcp_repo_mind::git::Git;

#[test]
fn head_appears_with_the_first_commit() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    let git = Git::new(repo.path());
    assert!(git.is_repo().unwrap());
    assert_eq!(git.head().unwrap(), None);

    write(repo.path(), &[("a.txt", "one\n")]);
    commit_all(repo.path(), "first");
    let head = git.head().unwrap().expect("HEAD exists");
    assert!(
        head.len() >= 40 && head.chars().all(|c| c.is_ascii_hexdigit()),
        "{head}"
    );
}

#[test]
fn show_file_reads_committed_contents_relative_to_the_root() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    write(
        repo.path(),
        &[("sub/a.txt", "committed\n"), ("top.txt", "top\n")],
    );
    commit_all(repo.path(), "first");
    write(repo.path(), &[("sub/a.txt", "edited\n")]);

    let git = Git::new(repo.path());
    assert_eq!(
        git.show_file("HEAD", "sub/a.txt").unwrap().as_deref(),
        Some("committed\n")
    );
    assert_eq!(git.show_file("HEAD", "sub/missing.txt").unwrap(), None);
    assert_eq!(git.show_file("no-such-rev", "top.txt").unwrap(), None);

    let nested = Git::new(&repo.path().join("sub"));
    assert!(nested.is_repo().unwrap());
    assert_eq!(
        nested.show_file("HEAD", "a.txt").unwrap().as_deref(),
        Some("committed\n")
    );
}

#[test]
fn failures_quote_the_command_and_stderr() {
    if !git_available() {
        return;
    }
    let repo = init_repo();
    let error = Git::new(repo.path())
        .run(&["rev-parse", "--verify", "no-such-ref"])
        .unwrap_err();
    match error {
        AppError::Git(message) => {
            assert!(
                message.starts_with("`git rev-parse --verify no-such-ref` failed: "),
                "{message}"
            );
            assert!(message.len() > "`git rev-parse --verify no-such-ref` failed: ".len());
        }
        other => panic!("expected AppError::Git, got {other:?}"),
    }
}

#[test]
fn plain_directories_are_not_repositories() {
    if !git_available() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let inside_some_repo = std::process::Command::new("git")
        .arg("-C")
        .arg(dir.path())
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .is_ok_and(|output| output.status.success());
    if inside_some_repo {
        return;
    }
    let git = Git::new(dir.path());
    assert!(!git.is_repo().unwrap());
    assert_eq!(git.head().unwrap(), None);
}
