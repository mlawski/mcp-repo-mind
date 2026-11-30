mod common;

use std::fs;

use mcp_repo_mind::tools::ToolError;
use serde_json::{Value, json};

fn search(dir: &tempfile::TempDir, args: Value) -> Result<String, ToolError> {
    common::call_tool(&common::context(dir.path()), "search_text", args)
}

#[test]
fn finds_literal_text_in_docs_configs_and_unsupported_source() {
    let dir = tempfile::tempdir().unwrap();
    common::write_tree(
        dir.path(),
        &[
            ("README.md", "Use cache.key here.\n"),
            ("config.json", "{\"cache.key\": true}\n"),
            ("Program.cs", "// cache.key\n"),
            ("other.txt", "cacheXkey\n"),
        ],
    );
    let out = search(&dir, json!({ "query": "cache.key" })).unwrap();
    assert!(
        out.starts_with("Text search: 3 matching line(s); 4 file(s) examined.\n"),
        "{out}"
    );
    assert!(out.contains("README.md:1:5: Use cache.key here."), "{out}");
    assert!(
        out.contains("config.json:1:3: {\"cache.key\": true}"),
        "{out}"
    );
    assert!(out.contains("Program.cs:1:4: // cache.key"), "{out}");
    assert!(!out.contains("other.txt:"), "{out}");
}

#[test]
fn path_filters_have_directory_boundaries_and_accept_files() {
    let dir = tempfile::tempdir().unwrap();
    common::write_tree(
        dir.path(),
        &[
            ("docs/a.md", "hit\n"),
            ("docs/nested/b.md", "hit\n"),
            ("docs-old/c.md", "hit\n"),
        ],
    );
    let out = search(&dir, json!({ "query": "hit", "path": "docs" })).unwrap();
    assert!(
        out.contains("2 matching line(s); 2 file(s) examined"),
        "{out}"
    );
    assert!(out.contains("docs/nested/b.md:"), "{out}");
    assert!(!out.contains("docs-old"), "{out}");
    let out = search(&dir, json!({ "query": "hit", "path": "docs/a.md" })).unwrap();
    assert!(
        out.contains("1 matching line(s); 1 file(s) examined"),
        "{out}"
    );
    assert!(out.contains("docs/a.md:1:1: hit"), "{out}");
}

#[test]
fn honors_ignores_hidden_files_minified_files_and_vendor_directories() {
    let dir = tempfile::tempdir().unwrap();
    common::write_tree(
        dir.path(),
        &[
            (".gitignore", "ignored/\n"),
            (".repomindignore", "generated/\n"),
            ("ignored/a.md", "hit\n"),
            ("generated/a.txt", "hit\n"),
            (".hidden.txt", "hit\n"),
            ("node_modules/a.txt", "hit\n"),
            ("target/a.txt", "hit\n"),
            ("vendor.min.js", "hit\n"),
            ("visible.txt", "hit\n"),
        ],
    );
    let out = search(&dir, json!({ "query": "hit" })).unwrap();
    assert_eq!(
        out,
        "Text search: 1 matching line(s); 1 file(s) examined.\nvisible.txt:1:1: hit\n"
    );
    let out = search(&dir, json!({ "query": "hit", "path": "ignored/a.md" })).unwrap();
    assert_eq!(
        out,
        "Text search: 0 matching line(s); 0 file(s) examined.\n"
    );
}

#[test]
fn case_folding_is_opt_in_and_whitespace_is_literal() {
    let dir = tempfile::tempdir().unwrap();
    common::write_tree(dir.path(), &[("a.txt", "TOKEN token\n  Token\n")]);
    let out = search(&dir, json!({ "query": "token" })).unwrap();
    assert!(out.contains("1 matching line(s)"), "{out}");
    assert!(out.contains("a.txt:1:7:"), "{out}");
    let out = search(&dir, json!({ "query": "token", "case_sensitive": false })).unwrap();
    assert!(out.contains("2 matching line(s)"), "{out}");
    assert!(out.contains("a.txt:1:1:"), "{out}");
    assert!(out.contains("a.txt:2:3:"), "{out}");
    let out = search(&dir, json!({ "query": "  " })).unwrap();
    assert!(out.contains("a.txt:2:1:"), "{out}");
    assert!(!out.contains("a.txt:1:"), "{out}");
}

#[test]
fn result_limit_counts_matching_lines_and_only_warns_when_incomplete() {
    let dir = tempfile::tempdir().unwrap();
    common::write_tree(dir.path(), &[("a.txt", "hit hit\nhit\n")]);
    let exact = search(&dir, json!({ "query": "hit", "max_results": 2 })).unwrap();
    assert!(exact.contains("2 matching line(s)"), "{exact}");
    assert!(!exact.contains("incomplete"), "{exact}");
    let out = search(&dir, json!({ "query": "hit", "max_results": 1 })).unwrap();
    assert!(out.contains("1 matching line(s)"), "{out}");
    assert!(!out.contains("a.txt:2:"), "{out}");
    assert!(
        out.contains("Search incomplete: result limit reached"),
        "{out}"
    );
}

#[test]
fn skips_binary_and_invalid_utf8_and_reports_oversized_files() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("binary.dat"), b"hit\0").unwrap();
    fs::write(dir.path().join("invalid.txt"), b"hit\xff").unwrap();
    fs::write(dir.path().join("large.txt"), vec![b'x'; 1024 * 1024 + 1]).unwrap();
    common::write_tree(dir.path(), &[("good.txt", "hit\n")]);
    let out = search(&dir, json!({ "query": "hit" })).unwrap();
    assert!(out.contains("good.txt:1:1: hit"), "{out}");
    assert!(
        out.contains("Skipped: 1 oversized, 2 binary/non-UTF-8, 0 unreadable"),
        "{out}"
    );
    assert!(!out.contains("binary.dat:"), "{out}");
    assert!(!out.contains("invalid.txt:"), "{out}");
    assert!(!out.contains("large.txt:"), "{out}");
}

#[test]
fn snippets_include_distant_matches_without_splitting_utf8() {
    let dir = tempfile::tempdir().unwrap();
    let line = format!("{}needle{}", "\u{00e9}".repeat(300), "z".repeat(300));
    common::write_tree(dir.path(), &[("long.txt", &line)]);
    let out = search(&dir, json!({ "query": "needle" })).unwrap();
    let result = out.lines().nth(1).unwrap();
    let snippet = result.strip_prefix("long.txt:1:601: ").unwrap();
    assert!(snippet.starts_with("..."), "{snippet}");
    assert!(snippet.contains("needle"), "{snippet}");
    assert!(snippet.ends_with("..."), "{snippet}");
    assert!(snippet.chars().count() <= 166, "{snippet}");
    let out = search(&dir, json!({ "query": "NEEDLE", "case_sensitive": false })).unwrap();
    assert!(out.contains("long.txt:1:601:"), "{out}");
}

#[test]
fn rejects_empty_multiline_unknown_and_outside_path_arguments() {
    let dir = tempfile::tempdir().unwrap();
    for args in [
        json!({}),
        json!({ "query": "" }),
        json!({ "query": "a\nb" }),
        json!({ "query": "\r" }),
        json!({ "query": "\0" }),
        json!({ "query": "hit", "path": "../" }),
        json!({ "query": "hit", "path": "missing" }),
        json!({ "query": "hit", "max_results": -1 }),
        json!({ "query": "hit", "regex": true }),
    ] {
        assert!(
            matches!(search(&dir, args.clone()), Err(ToolError::InvalidArgs(_))),
            "{args}"
        );
    }
}

#[cfg(unix)]
#[test]
fn does_not_follow_file_or_directory_symlinks() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    common::write_tree(outside.path(), &[("outside.txt", "hit\n")]);
    symlink(
        outside.path().join("outside.txt"),
        dir.path().join("file.txt"),
    )
    .unwrap();
    symlink(outside.path(), dir.path().join("linked")).unwrap();
    let out = search(&dir, json!({ "query": "hit" })).unwrap();
    assert_eq!(
        out,
        "Text search: 0 matching line(s); 0 file(s) examined.\n"
    );
    assert!(matches!(
        search(&dir, json!({ "query": "hit", "path": "linked" })),
        Err(ToolError::InvalidArgs(_))
    ));
}
