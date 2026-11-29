use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::lang::queries::source;
use mcp_repo_mind::parse::{RefKind, SymbolKind, parse_source};

const SOURCE: &str = r#"package store

import "fmt"

// Reader reads.
type Reader interface {
	Read(p []byte) (int, error)
}

type (
	ID    int
	Alias = string
)

type Server struct {
	port int
}

const Limit = 10

func New(port int) *Server {
	return &Server{port: port}
}

func (s *Server) Start() error {
	fmt.Println(s.port)
	return helper(s)
}

func (s Server) Name() string { return "x" }

func (s *Stack[T]) Push(v T) {}
"#;

fn line_of(needle: &str) -> usize {
    SOURCE.lines().position(|l| l.contains(needle)).unwrap() + 1
}

#[test]
fn types_functions_and_methods() {
    let parsed = parse_source(Lang::Go, SOURCE).unwrap();
    assert!(!parsed.has_errors);
    let defs: Vec<(&str, SymbolKind, &str)> = parsed
        .defs
        .iter()
        .map(|d| (d.qualified.as_str(), d.kind, d.signature.as_str()))
        .collect();
    assert_eq!(
        defs,
        [
            ("Reader", SymbolKind::Interface, "type Reader interface"),
            (
                "Reader.Read",
                SymbolKind::Method,
                "Read(p []byte) (int, error)"
            ),
            ("ID", SymbolKind::Type, "ID int"),
            ("Alias", SymbolKind::Type, "Alias = string"),
            ("Server", SymbolKind::Struct, "type Server struct"),
            ("Limit", SymbolKind::Const, "const Limit = 10"),
            ("New", SymbolKind::Function, "func New(port int) *Server"),
            (
                "Server.Start",
                SymbolKind::Method,
                "func (s *Server) Start() error"
            ),
            (
                "Server.Name",
                SymbolKind::Method,
                "func (s Server) Name() string"
            ),
            (
                "Stack.Push",
                SymbolKind::Method,
                "func (s *Stack[T]) Push(v T)"
            ),
        ]
    );
}

#[test]
fn interface_body_starts_at_the_brace() {
    let parsed = parse_source(Lang::Go, SOURCE).unwrap();
    let reader = &parsed.defs[0];
    let body = reader.body.unwrap();
    assert_eq!(&SOURCE[body.start_byte..body.start_byte + 1], "{");
    assert_eq!(body.start_line, line_of("type Reader"));
    assert_eq!(reader.span.end_line, line_of("Read(p []byte)") + 1);
}

#[test]
fn receivers_and_calls_are_references() {
    let parsed = parse_source(Lang::Go, SOURCE).unwrap();
    let find = |name: &str, line: usize| {
        parsed
            .refs
            .iter()
            .find(|r| r.name == name && r.line == line)
            .map(|r| r.kind)
    };
    assert_eq!(
        find("Server", line_of("func (s *Server) Start")),
        Some(RefKind::Type)
    );
    assert_eq!(find("Println", line_of("fmt.Println")), Some(RefKind::Call));
    assert_eq!(
        find("helper", line_of("return helper")),
        Some(RefKind::Call)
    );
    assert_eq!(find("Start", line_of("func (s *Server) Start")), None);
}

#[test]
fn every_language_has_a_query() {
    for lang in Lang::ALL {
        assert!(source(lang).is_some(), "{lang:?}");
    }
}
