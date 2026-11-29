use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::parse::{RefKind, SymbolKind, parse_source, read_source};

const SOURCE: &str = r#"
/// A server.
pub struct Server {
    port: u16,
}

pub struct Id(u64);

pub enum Mode { Fast, Slow }

pub trait Handler {
    fn handle(&self, input: &str) -> String;
}

impl Server {
    pub fn new(port: u16) -> Self {
        Server { port }
    }

    pub fn start(&self) -> Result<(), String> {
        let handler = Echo;
        helper(handler.handle("hi"));
        println!("{}", self.port);
        Ok(())
    }
}

impl<T> Handler for Wrapper<T> {
    fn handle(&self, input: &str) -> String {
        input.to_string()
    }
}

mod util {
    pub fn helper(_s: String) {}
}

pub const MAX_PORT: u16 = 65535;
type Alias = Vec<u8>;
macro_rules! shout {
    ($e:expr) => { println!("{}", $e) };
}
"#;

fn line_of(needle: &str) -> usize {
    SOURCE.lines().position(|l| l.contains(needle)).unwrap() + 1
}

#[test]
fn definitions_kinds_and_signatures() {
    let parsed = parse_source(Lang::Rust, SOURCE).unwrap();
    assert!(!parsed.has_errors);
    let defs: Vec<(&str, SymbolKind, &str)> = parsed
        .defs
        .iter()
        .map(|d| (d.qualified.as_str(), d.kind, d.signature.as_str()))
        .collect();
    assert_eq!(
        defs,
        [
            ("Server", SymbolKind::Struct, "pub struct Server"),
            ("Id", SymbolKind::Struct, "pub struct Id(u64);"),
            ("Mode", SymbolKind::Enum, "pub enum Mode"),
            ("Handler", SymbolKind::Trait, "pub trait Handler"),
            (
                "Handler::handle",
                SymbolKind::Method,
                "fn handle(&self, input: &str) -> String;"
            ),
            ("Server", SymbolKind::Impl, "impl Server"),
            (
                "Server::new",
                SymbolKind::Method,
                "pub fn new(port: u16) -> Self"
            ),
            (
                "Server::start",
                SymbolKind::Method,
                "pub fn start(&self) -> Result<(), String>"
            ),
            (
                "Wrapper",
                SymbolKind::Impl,
                "impl<T> Handler for Wrapper<T>"
            ),
            (
                "Wrapper::handle",
                SymbolKind::Method,
                "fn handle(&self, input: &str) -> String"
            ),
            ("util", SymbolKind::Module, "mod util"),
            (
                "util::helper",
                SymbolKind::Function,
                "pub fn helper(_s: String)"
            ),
            (
                "MAX_PORT",
                SymbolKind::Const,
                "pub const MAX_PORT: u16 = 65535;"
            ),
            ("Alias", SymbolKind::Type, "type Alias = Vec<u8>;"),
            ("shout", SymbolKind::Macro, "macro_rules! shout"),
        ]
    );
}

#[test]
fn spans_parents_and_depths() {
    let parsed = parse_source(Lang::Rust, SOURCE).unwrap();
    let start = parsed
        .defs
        .iter()
        .find(|d| d.qualified == "Server::start")
        .unwrap();
    assert_eq!(start.span.start_line, line_of("pub fn start"));
    assert_eq!(start.span.end_line, line_of("Ok(())") + 1);
    let body = start.body.unwrap();
    assert_eq!(body.start_line, line_of("pub fn start"));
    assert_eq!(&SOURCE[body.start_byte..body.start_byte + 1], "{");
    assert_eq!(start.depth, 1);
    let parent = &parsed.defs[start.parent.unwrap()];
    assert_eq!(
        (parent.kind, parent.name.as_str()),
        (SymbolKind::Impl, "Server")
    );

    let server = &parsed.defs[0];
    assert_eq!(server.span.start_line, line_of("pub struct Server"));
    assert_eq!(server.span.end_line, line_of("port: u16,") + 1);
    assert_eq!(parsed.line_count, SOURCE.lines().count());
}

#[test]
fn references_are_classified() {
    let parsed = parse_source(Lang::Rust, SOURCE).unwrap();
    let find = |name: &str, line: usize| {
        parsed
            .refs
            .iter()
            .find(|r| r.name == name && r.line == line)
            .map(|r| r.kind)
    };
    let call_line = line_of("helper(handler");
    assert_eq!(find("helper", call_line), Some(RefKind::Call));
    assert_eq!(find("handle", call_line), Some(RefKind::Call));
    assert_eq!(find("handler", call_line), Some(RefKind::Name));
    assert_eq!(
        find("println", line_of("println!(\"{}\", self")),
        Some(RefKind::Call)
    );
    assert_eq!(find("Ok", line_of("Ok(())")), Some(RefKind::Call));
    assert_eq!(find("Result", line_of("pub fn start")), Some(RefKind::Type));
    // `impl Server` extends a type, so its name is a reference, not a definition.
    assert_eq!(find("Server", line_of("impl Server")), Some(RefKind::Type));
    // Definition names and short identifiers are skipped.
    assert_eq!(find("start", line_of("pub fn start")), None);
    assert_eq!(find("Server", line_of("pub struct Server")), None);
    assert!(parsed.refs.iter().all(|r| r.name.len() >= 2));

    let helper = parsed.refs.iter().find(|r| r.name == "helper").unwrap();
    let text = SOURCE.lines().nth(helper.line - 1).unwrap();
    assert_eq!(&text[helper.column - 1..helper.column - 1 + 6], "helper");
}

#[test]
fn syntax_errors_are_tolerated() {
    let parsed = parse_source(Lang::Rust, "fn broken( {\n\nfn fine() {}\n").unwrap();
    assert!(parsed.has_errors);
    assert!(
        parsed.defs.iter().any(|d| d.name == "fine"),
        "{:?}",
        parsed.defs
    );
}

#[test]
fn read_source_strips_bom_and_decodes_lossily() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.rs");
    std::fs::write(&path, b"\xEF\xBB\xBFfn a() {} // \xFF\n").unwrap();
    let text = read_source(&path).unwrap();
    assert!(text.starts_with("fn a()"));
    assert!(text.contains('\u{FFFD}'));
    let parsed = parse_source(Lang::Rust, &text).unwrap();
    assert_eq!(parsed.defs[0].name, "a");
    assert!(read_source(&dir.path().join("missing.rs")).is_err());
}
