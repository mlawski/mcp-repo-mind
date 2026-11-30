use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::parse::{RefKind, SymbolKind, parse_source};

const SOURCE: &str = r#"#include <vector>

namespace net::http {

template <typename T>
class Server : public Base {
 public:
  Server(int port);
  ~Server();
  void start() const;
  bool operator==(const Server& o) const;
  int& at(int i) { return data[i]; }
};

struct Options { int port; };

}  // namespace net::http

void net::http::Server::start() const {
  helper();
  obj.run();
  std::sort(first, last);
  make<int>();
}

using Alias = std::vector<int>;
enum class Color { Red };
#define CHECK(x) assert(x)
"#;

fn line_of(needle: &str) -> usize {
    SOURCE.lines().position(|l| l.contains(needle)).unwrap() + 1
}

#[test]
fn namespaces_classes_and_methods() {
    let parsed = parse_source(Lang::Cpp, SOURCE).unwrap();
    assert!(!parsed.has_errors);
    let defs: Vec<(&str, SymbolKind, &str)> = parsed
        .defs
        .iter()
        .map(|d| (d.qualified.as_str(), d.kind, d.signature.as_str()))
        .collect();
    assert_eq!(
        defs,
        [
            ("net::http", SymbolKind::Module, "namespace net::http"),
            (
                "net::http::Server",
                SymbolKind::Class,
                "class Server : public Base"
            ),
            (
                "net::http::Server::Server",
                SymbolKind::Method,
                "Server(int port);"
            ),
            (
                "net::http::Server::~Server",
                SymbolKind::Method,
                "~Server();"
            ),
            (
                "net::http::Server::start",
                SymbolKind::Method,
                "void start() const;"
            ),
            (
                "net::http::Server::operator==",
                SymbolKind::Method,
                "bool operator==(const Server& o) const;"
            ),
            (
                "net::http::Server::at",
                SymbolKind::Method,
                "int& at(int i)"
            ),
            ("net::http::Options", SymbolKind::Struct, "struct Options"),
            (
                "net::http::Server::start",
                SymbolKind::Function,
                "void net::http::Server::start() const"
            ),
            ("Alias", SymbolKind::Type, "using Alias = std::vector<int>;"),
            ("Color", SymbolKind::Enum, "enum class Color"),
            ("CHECK", SymbolKind::Macro, "#define CHECK(x) assert(x)"),
        ]
    );
}

#[test]
fn qualified_definition_names() {
    let parsed = parse_source(Lang::Cpp, SOURCE).unwrap();
    let out_of_class = parsed
        .defs
        .iter()
        .find(|d| d.kind == SymbolKind::Function && d.name == "start")
        .unwrap();
    assert_eq!(out_of_class.parent, None);
    assert_eq!(
        out_of_class.span.start_line,
        line_of("void net::http::Server::start")
    );

    let find = |name: &str, line: usize| {
        parsed
            .refs
            .iter()
            .find(|r| r.name == name && r.line == line)
            .map(|r| r.kind)
    };
    let def_line = line_of("void net::http::Server::start");
    assert_eq!(find("start", def_line), None);
    assert_eq!(find("Server", def_line), Some(RefKind::Name));
}

#[test]
fn calls_of_every_shape() {
    let parsed = parse_source(Lang::Cpp, SOURCE).unwrap();
    let find = |name: &str, line: usize| {
        parsed
            .refs
            .iter()
            .find(|r| r.name == name && r.line == line)
            .map(|r| r.kind)
    };
    assert_eq!(find("helper", line_of("helper();")), Some(RefKind::Call));
    assert_eq!(find("run", line_of("obj.run")), Some(RefKind::Call));
    assert_eq!(find("obj", line_of("obj.run")), Some(RefKind::Name));
    assert_eq!(find("sort", line_of("std::sort")), Some(RefKind::Call));
    assert_eq!(find("make", line_of("make<int>")), Some(RefKind::Call));
    assert_eq!(find("Base", line_of("public Base")), Some(RefKind::Type));
}

#[test]
fn repeated_references_on_one_line_keep_distinct_columns() {
    let source = "void f() {\n  consume(value, value);\n}\n";
    let parsed = parse_source(Lang::Cpp, source).unwrap();
    assert!(!parsed.has_errors);
    let refs: Vec<_> = parsed.refs.iter().filter(|r| r.name == "value").collect();
    assert_eq!(refs.len(), 2);
    assert_ne!(refs[0].column, refs[1].column);
    let line_text = source.lines().nth(1).unwrap();
    for r in &refs {
        assert!(
            line_text[r.column - 1..].starts_with("value"),
            "column {} does not point at `value`",
            r.column
        );
    }
}
