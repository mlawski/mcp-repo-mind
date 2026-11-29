use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use mcp_repo_mind::index::{FileIndex, Index, in_scope};
use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::parse::{SymbolKind, parse_source};
use mcp_repo_mind::workspace::SourceFile;

fn source_file(rel: &str, size: u64, mtime: Option<SystemTime>) -> SourceFile {
    SourceFile {
        rel: rel.to_string(),
        abs: PathBuf::from(rel),
        lang: Lang::from_path(Path::new(rel)).expect("supported extension"),
        size,
        mtime,
    }
}

fn entry(rel: &str, source: &str) -> Arc<FileIndex> {
    let file = source_file(rel, source.len() as u64, None);
    let parsed = parse_source(file.lang, source).expect("parses");
    Arc::new(FileIndex::new(&file, parsed))
}

#[test]
fn counts_references_per_name() {
    let file = entry(
        "src/a.rs",
        "fn main() {\n    helper();\n    helper();\n    other();\n}\nfn helper() {}\n",
    );
    assert_eq!(file.ref_count("helper"), 2);
    assert_eq!(file.ref_count("other"), 1);
    assert_eq!(file.ref_count("main"), 0);
    assert_eq!(file.ref_count("missing"), 0);
    let names: Vec<&str> = file.refs.iter().map(|r| r.name.as_str()).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(names, sorted);
    assert_eq!(file.line_count, 6);
}

#[test]
fn freshness_needs_same_size_and_mtime() {
    let when = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    let file = source_file("a.py", 10, Some(when));
    let parsed = parse_source(Lang::Python, "x = 1\n").expect("parses");
    let entry = FileIndex::new(&file, parsed);
    assert!(entry.is_fresh(&file));
    assert!(!entry.is_fresh(&source_file("a.py", 11, Some(when))));
    let later = when + Duration::from_secs(1);
    assert!(!entry.is_fresh(&source_file("a.py", 10, Some(later))));

    let unknown = FileIndex::new(&source_file("b.py", 10, None), Default::default());
    assert!(!unknown.is_fresh(&source_file("b.py", 10, None)));
}

#[test]
fn looks_up_files_and_definitions() {
    let index = Index::new(
        vec![
            entry(
                "src/b.rs",
                "pub struct Server;\nimpl Server {\n    pub fn new() -> Self { Server }\n}\n",
            ),
            entry("src/a.rs", "fn new() {}\n"),
        ],
        false,
        0,
        7,
    );
    let rels: Vec<&str> = index.files.iter().map(|f| f.rel.as_str()).collect();
    assert_eq!(rels, ["src/a.rs", "src/b.rs"]);
    assert_eq!(index.file_index("src/b.rs"), Some(1));
    assert_eq!(index.file("src/a.rs").map(|f| f.defs.len()), Some(1));
    assert!(index.file("src/c.rs").is_none());
    assert_eq!(index.generation, 7);

    let news: Vec<&str> = index
        .defs_named("new")
        .iter()
        .map(|&id| index.def(id).qualified.as_str())
        .collect();
    assert_eq!(news, ["new", "Server::new"]);
    let servers: Vec<SymbolKind> = index
        .defs_named("Server")
        .iter()
        .map(|&id| index.def(id).kind)
        .collect();
    assert_eq!(servers, [SymbolKind::Struct, SymbolKind::Impl]);
    assert!(index.defs_named("nothing").is_empty());
    assert_eq!(index.symbol_count(), 4);
    assert_eq!(index.names().count(), 2);
}

#[test]
fn scope_matches_whole_path_segments() {
    assert!(in_scope("src/a.rs", ""));
    assert!(in_scope("src/a.rs", "src"));
    assert!(in_scope("src/a.rs", "src/a.rs"));
    assert!(in_scope("src/net/a.rs", "src/net"));
    assert!(!in_scope("src2/a.rs", "src"));
    assert!(!in_scope("src/a.rs", "src/a"));
}
