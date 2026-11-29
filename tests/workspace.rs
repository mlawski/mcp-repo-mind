use std::fs;

use mcp_repo_mind::workspace::Workspace;

fn workspace() -> (tempfile::TempDir, Workspace) {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("src")).unwrap();
    fs::write(dir.path().join("src/main.rs"), "fn main() {}\n").unwrap();
    let ws = Workspace::open(dir.path()).unwrap();
    (dir, ws)
}

#[test]
fn open_rejects_missing_and_non_directories() {
    let (dir, _ws) = workspace();
    assert!(Workspace::open(&dir.path().join("missing")).is_err());
    assert!(Workspace::open(&dir.path().join("src/main.rs")).is_err());
}

#[test]
fn normalizes_relative_inputs() {
    let (_dir, ws) = workspace();
    assert_eq!(ws.normalize("src/main.rs").unwrap(), "src/main.rs");
    assert_eq!(ws.normalize("./src//main.rs").unwrap(), "src/main.rs");
    assert_eq!(ws.normalize("src\\main.rs").unwrap(), "src/main.rs");
    assert_eq!(ws.normalize(" src/main.rs ").unwrap(), "src/main.rs");
    assert_eq!(ws.normalize("src/x/../main.rs").unwrap(), "src/main.rs");
    assert_eq!(ws.normalize("").unwrap(), "");
    assert_eq!(ws.normalize(".").unwrap(), "");
}

#[test]
fn rejects_traversal() {
    let (_dir, ws) = workspace();
    assert!(ws.normalize("..").is_err());
    assert!(ws.normalize("../outside.rs").is_err());
    assert!(ws.normalize("src/../../outside.rs").is_err());
    assert!(ws.resolve("..\\..\\windows").is_err());
}

#[test]
fn accepts_absolute_paths_inside_root_only() {
    let (_dir, ws) = workspace();
    let inside = ws.root().join("src").join("main.rs");
    assert_eq!(
        ws.normalize(&inside.display().to_string()).unwrap(),
        "src/main.rs"
    );
    let other = tempfile::tempdir().unwrap();
    let outside = other.path().canonicalize().unwrap().join("x.rs");
    assert!(ws.normalize(&outside.display().to_string()).is_err());
}

#[test]
fn converts_between_relative_and_absolute() {
    let (_dir, ws) = workspace();
    let absolute = ws.resolve("src/main.rs").unwrap();
    assert!(absolute.is_file());
    assert_eq!(ws.relative(&absolute).as_deref(), Some("src/main.rs"));
    assert_eq!(ws.absolute(""), ws.root());
    assert_eq!(ws.relative(ws.root()).as_deref(), Some(""));
    let other = tempfile::tempdir().unwrap();
    assert_eq!(ws.relative(other.path()), None);
}

#[cfg(unix)]
#[test]
fn rejects_symlink_escapes() {
    let (dir, ws) = workspace();
    let other = tempfile::tempdir().unwrap();
    fs::write(other.path().join("secret.rs"), "").unwrap();
    std::os::unix::fs::symlink(other.path(), dir.path().join("link")).unwrap();
    assert!(ws.resolve("link/secret.rs").is_err());
}
