use std::fs;
use std::path::Path;
use std::sync::Arc;

use mcp_repo_mind::index::{build, refresh};
use mcp_repo_mind::workspace::{WalkOptions, Workspace};

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().expect("has parent")).expect("mkdir");
    fs::write(path, text).expect("write");
}

fn rels(index: &mcp_repo_mind::index::Index) -> Vec<&str> {
    index.files.iter().map(|f| f.rel.as_str()).collect()
}

#[test]
fn build_indexes_source_files_only() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "src/lib.rs", "pub fn alpha() {}\n");
    write(dir.path(), "app/main.py", "def beta():\n    alpha()\n");
    write(dir.path(), "README.md", "# not code\n");
    let workspace = Workspace::open(dir.path()).expect("open");

    let index = build(&workspace, &WalkOptions::default());
    assert_eq!(rels(&index), ["app/main.py", "src/lib.rs"]);
    assert_eq!(index.generation, 1);
    assert_eq!(index.defs_named("alpha").len(), 1);
    assert_eq!(index.defs_named("beta").len(), 1);
    let main = index.file("app/main.py").expect("indexed");
    assert_eq!(main.ref_count("alpha"), 1);
}

#[test]
fn refresh_reuses_unchanged_files_and_sees_changes() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "src/lib.rs", "pub fn alpha() {}\n");
    write(dir.path(), "app/main.py", "def beta():\n    pass\n");
    let workspace = Workspace::open(dir.path()).expect("open");
    let options = WalkOptions::default();
    let first = build(&workspace, &options);

    assert!(refresh(&workspace, &options, &first).is_none());

    write(
        dir.path(),
        "src/lib.rs",
        "pub fn gamma() {}\npub fn delta() {}\n",
    );
    write(dir.path(), "src/extra.rs", "pub fn epsilon() {}\n");
    let second = refresh(&workspace, &options, &first).expect("changes detected");
    assert_eq!(second.generation, 2);
    assert_eq!(rels(&second), ["app/main.py", "src/extra.rs", "src/lib.rs"]);
    let old_main = first.file("app/main.py").expect("indexed");
    let new_main = second.file("app/main.py").expect("indexed");
    assert!(Arc::ptr_eq(old_main, new_main));
    assert!(second.defs_named("alpha").is_empty());
    assert_eq!(second.defs_named("gamma").len(), 1);
    assert_eq!(second.defs_named("epsilon").len(), 1);

    fs::remove_file(dir.path().join("app/main.py")).expect("remove");
    let third = refresh(&workspace, &options, &second).expect("deletion detected");
    assert_eq!(third.generation, 3);
    assert!(third.file("app/main.py").is_none());
    assert!(third.defs_named("beta").is_empty());
}

#[test]
fn parallel_build_indexes_every_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    for i in 0..40 {
        write(
            dir.path(),
            &format!("src/m{i:02}.rs"),
            &format!("pub fn f{i}() {{}}\n"),
        );
    }
    let workspace = Workspace::open(dir.path()).expect("open");
    let index = build(&workspace, &WalkOptions::default());
    assert_eq!(index.files.len(), 40);
    for i in 0..40 {
        let ids = index.defs_named(&format!("f{i}"));
        assert_eq!(ids.len(), 1, "f{i}");
        assert_eq!(index.files[ids[0].file].rel, format!("src/m{i:02}.rs"));
    }
}
