mod common;

use mcp_repo_mind::parse::SymbolKind;
use mcp_repo_mind::tools::ToolError;
use mcp_repo_mind::tools::shared::{
    MAX_SNIPPET_CHARS, kind_arg, kind_matches, kind_schema, load_file, name_parts,
    qualified_matches, scope_arg, snippet,
};

#[test]
fn qualified_names_split_on_both_separators() {
    assert_eq!(name_parts("net::Server.start"), ["net", "Server", "start"]);
    assert_eq!(name_parts(" start "), ["start"]);
    assert!(name_parts("::").is_empty());
    assert!(qualified_matches(
        "app::Server::start",
        &["Server", "start"]
    ));
    assert!(qualified_matches("Server.start", &["start"]));
    assert!(!qualified_matches("Server::restart", &["start"]));
    assert!(!qualified_matches("Server::start", &[]));
}

#[test]
fn kinds_parse_and_function_includes_methods() {
    assert_eq!(kind_arg(None).unwrap(), None);
    assert_eq!(kind_arg(Some("fn")).unwrap(), Some(SymbolKind::Function));
    let error = kind_arg(Some("widget")).unwrap_err();
    assert!(
        matches!(&error, ToolError::InvalidArgs(message) if message.contains("struct")),
        "{error:?}"
    );
    assert!(kind_matches(None, SymbolKind::Impl));
    assert!(kind_matches(Some(SymbolKind::Function), SymbolKind::Method));
    assert!(!kind_matches(
        Some(SymbolKind::Method),
        SymbolKind::Function
    ));
    assert!(kind_matches(Some(SymbolKind::Struct), SymbolKind::Struct));
    let schema = kind_schema();
    assert_eq!(
        schema["enum"].as_array().unwrap().len(),
        SymbolKind::ALL.len()
    );
    assert_eq!(schema["enum"][0], "function");
}

#[test]
fn snippets_are_trimmed_and_capped_on_char_boundaries() {
    assert_eq!(snippet("    let x = 1;  "), "let x = 1;");
    let long = "é".repeat(MAX_SNIPPET_CHARS + 5);
    let cut = snippet(&long);
    assert!(cut.ends_with("..."));
    assert_eq!(cut.chars().count(), MAX_SNIPPET_CHARS + 3);
}

#[test]
fn scope_and_file_arguments_are_validated() {
    let dir = tempfile::tempdir().unwrap();
    common::write_tree(
        dir.path(),
        &[("src/lib.rs", "pub fn one() {}\n"), ("notes.txt", "hi\n")],
    );
    let ctx = common::context(dir.path());

    assert_eq!(scope_arg(&ctx, None).unwrap(), "");
    assert_eq!(scope_arg(&ctx, Some("./src/")).unwrap(), "src");
    assert!(matches!(
        scope_arg(&ctx, Some("missing")),
        Err(ToolError::InvalidArgs(_))
    ));
    assert!(matches!(
        scope_arg(&ctx, Some("../outside")),
        Err(ToolError::InvalidArgs(_))
    ));

    let file = load_file(&ctx, "src\\lib.rs").unwrap();
    assert_eq!(file.rel, "src/lib.rs");
    assert_eq!(file.parsed.defs[0].name, "one");

    let cases = [
        ("", "root"),
        ("src", "directory"),
        ("src/nope.rs", "not found"),
        ("notes.txt", "unsupported"),
    ];
    for (path, needle) in cases {
        match load_file(&ctx, path) {
            Err(ToolError::InvalidArgs(message)) => {
                assert!(message.contains(needle), "{path}: {message}");
            }
            Err(other) => panic!("{path}: unexpected error {other:?}"),
            Ok(_) => panic!("{path}: expected an error"),
        }
    }
}
