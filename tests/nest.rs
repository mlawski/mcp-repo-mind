use mcp_repo_mind::parse::nest::{RawDef, nest};
use mcp_repo_mind::parse::{Span, SymbolKind};

fn span(start: usize, end: usize) -> Span {
    Span {
        start_byte: start,
        end_byte: end,
        start_line: start,
        end_line: end,
    }
}

fn raw(name: &str, kind: SymbolKind, start: usize, end: usize) -> RawDef {
    RawDef {
        name: name.to_string(),
        kind,
        span: span(start, end),
        body: None,
        scope: None,
        signature: name.to_string(),
    }
}

fn with_body(mut def: RawDef, start: usize, end: usize) -> RawDef {
    def.body = Some(span(start, end));
    def
}

#[test]
fn orders_and_nests_by_containment() {
    let defs = nest(
        vec![
            raw("helper", SymbolKind::Function, 50, 60),
            raw("run", SymbolKind::Function, 10, 20),
            raw("Server", SymbolKind::Impl, 0, 40),
        ],
        "::",
    );
    let names: Vec<&str> = defs.iter().map(|d| d.qualified.as_str()).collect();
    assert_eq!(names, ["Server", "Server::run", "helper"]);
    assert_eq!(defs[1].parent, Some(0));
    assert_eq!(defs[1].depth, 1);
    assert_eq!(defs[1].kind, SymbolKind::Method);
    assert_eq!(defs[2].parent, None);
    assert_eq!(defs[2].kind, SymbolKind::Function);
}

#[test]
fn functions_in_functions_stay_functions() {
    let defs = nest(
        vec![
            raw("outer", SymbolKind::Function, 0, 100),
            raw("inner", SymbolKind::Function, 10, 20),
        ],
        ".",
    );
    assert_eq!(defs[1].qualified, "outer.inner");
    assert_eq!(defs[1].kind, SymbolKind::Function);
}

#[test]
fn duplicates_merge_and_the_body_wins() {
    let mut plain = raw("Point", SymbolKind::Type, 0, 30);
    plain.signature = "struct Point { x: i32 }".to_string();
    let mut full = with_body(raw("Point", SymbolKind::Struct, 0, 30), 13, 30);
    full.signature = "struct Point".to_string();
    let defs = nest(vec![plain, full], "::");
    assert_eq!(defs.len(), 1);
    assert_eq!(defs[0].kind, SymbolKind::Struct);
    assert_eq!(defs[0].signature, "struct Point");
    assert_eq!(defs[0].body, Some(span(13, 30)));
}

#[test]
fn duplicates_fill_a_missing_scope() {
    let mut scoped = raw("Start", SymbolKind::Method, 0, 30);
    scoped.scope = Some("Server".to_string());
    let defs = nest(vec![raw("Start", SymbolKind::Method, 0, 30), scoped], ".");
    assert_eq!(defs.len(), 1);
    assert_eq!(defs[0].qualified, "Server.Start");
}

#[test]
fn equal_ranges_with_different_names_are_siblings() {
    let defs = nest(
        vec![
            raw("b", SymbolKind::Function, 0, 40),
            raw("a", SymbolKind::Function, 0, 40),
        ],
        ".",
    );
    assert_eq!(defs.len(), 2);
    assert_eq!(defs[0].name, "a");
    assert!(defs.iter().all(|d| d.parent.is_none() && d.depth == 0));
}

#[test]
fn scoped_names_are_split() {
    let defs = nest(
        vec![
            raw("net", SymbolKind::Module, 0, 100),
            raw("Server::start", SymbolKind::Function, 10, 20),
            raw("::global", SymbolKind::Function, 30, 40),
            raw("broken::", SymbolKind::Function, 50, 60),
            raw("  ", SymbolKind::Function, 70, 80),
        ],
        "::",
    );
    let names: Vec<(&str, &str)> = defs
        .iter()
        .map(|d| (d.name.as_str(), d.qualified.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("net", "net"),
            ("start", "net::Server::start"),
            ("global", "net::global"),
        ]
    );
    assert_eq!(defs[1].kind, SymbolKind::Function);
}

#[test]
fn explicit_scope_and_split_scope_combine() {
    let mut def = raw("inner::run", SymbolKind::Method, 0, 10);
    def.scope = Some("Outer".to_string());
    let defs = nest(vec![def], "::");
    assert_eq!(defs[0].qualified, "Outer::inner::run");
}

#[test]
fn typedef_struct_keeps_only_the_outer_definition() {
    let defs = nest(
        vec![
            with_body(raw("node_t", SymbolKind::Struct, 0, 50), 20, 45),
            with_body(raw("node_s", SymbolKind::Struct, 8, 45), 20, 45),
            raw("next", SymbolKind::Function, 25, 35),
        ],
        "::",
    );
    let names: Vec<&str> = defs.iter().map(|d| d.qualified.as_str()).collect();
    assert_eq!(names, ["node_t", "node_t::next"]);
    assert_eq!(defs[1].parent, Some(0));
    assert_eq!(defs[1].kind, SymbolKind::Method);
}
