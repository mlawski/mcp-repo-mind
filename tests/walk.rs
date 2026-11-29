use std::fs;
use std::path::Path;

use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::workspace::{WalkOptions, Workspace, walk};

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, "src/main.rs", "fn main() {}\n");
    write(root, "src/util.py", "def f():\n    pass\n");
    write(root, "web/app.tsx", "export const A = 1;\n");
    write(root, "README.md", "# readme\n");
    write(root, ".gitignore", "ignored/\n*.gen.go\n");
    write(root, "ignored/skip.rs", "fn x() {}\n");
    write(root, "api.gen.go", "package api\n");
    write(root, ".repomindignore", "generated/\n");
    write(root, "generated/out.c", "int x;\n");
    write(root, "node_modules/pkg/index.js", "module.exports = 1;\n");
    write(root, "target/debug/build.rs", "fn b() {}\n");
    write(root, ".hidden/secret.rs", "fn s() {}\n");
    write(root, "web/vendor.min.js", "var a=1;\n");
    dir
}

#[test]
fn honors_ignores_and_skip_lists() {
    let dir = fixture();
    let ws = Workspace::open(dir.path()).unwrap();
    let result = walk(&ws, &WalkOptions::default());
    let rels: Vec<&str> = result.files.iter().map(|file| file.rel.as_str()).collect();
    assert_eq!(rels, vec!["src/main.rs", "src/util.py", "web/app.tsx"]);
    assert!(!result.truncated);
    assert_eq!(result.skipped_large, 0);
    let main = &result.files[0];
    assert_eq!(main.lang, Lang::Rust);
    assert_eq!(main.size, 13);
    assert!(main.abs.is_file());
    assert!(main.mtime.is_some());
}

#[test]
fn skips_large_files() {
    let dir = fixture();
    write(dir.path(), "src/big.rs", &"x".repeat(2048));
    let ws = Workspace::open(dir.path()).unwrap();
    let options = WalkOptions {
        max_file_bytes: 1024,
        ..WalkOptions::default()
    };
    let result = walk(&ws, &options);
    assert_eq!(result.skipped_large, 1);
    assert!(result.files.iter().all(|file| file.rel != "src/big.rs"));
}

#[test]
fn truncates_at_max_files() {
    let dir = fixture();
    let ws = Workspace::open(dir.path()).unwrap();
    let options = WalkOptions {
        max_files: 2,
        ..WalkOptions::default()
    };
    let result = walk(&ws, &options);
    assert!(result.truncated);
    let rels: Vec<&str> = result.files.iter().map(|file| file.rel.as_str()).collect();
    assert_eq!(rels, vec!["src/main.rs", "src/util.py"]);
}
