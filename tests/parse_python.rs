use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::parse::{RefKind, SymbolKind, parse_source};

const SOURCE: &str = r#"import os


@dataclass
class Child(Base):
    """Doc."""

    limit = 10

    async def run(self, x: int) -> int:
        return helper(self.go(x))

    def go(self, x):
        return {"x": x}


def top(cls, value=None):
    def inner():
        pass
    return Child(value)
"#;

fn line_of(needle: &str) -> usize {
    SOURCE.lines().position(|l| l.contains(needle)).unwrap() + 1
}

#[test]
fn classes_methods_and_nested_functions() {
    let parsed = parse_source(Lang::Python, SOURCE).unwrap();
    assert!(!parsed.has_errors);
    let defs: Vec<(&str, SymbolKind, &str)> = parsed
        .defs
        .iter()
        .map(|d| (d.qualified.as_str(), d.kind, d.signature.as_str()))
        .collect();
    assert_eq!(
        defs,
        [
            ("Child", SymbolKind::Class, "class Child(Base)"),
            (
                "Child.run",
                SymbolKind::Method,
                "async def run(self, x: int) -> int"
            ),
            ("Child.go", SymbolKind::Method, "def go(self, x)"),
            ("top", SymbolKind::Function, "def top(cls, value=None)"),
            ("top.inner", SymbolKind::Function, "def inner()"),
        ]
    );
}

#[test]
fn bodies_start_at_the_first_statement() {
    let parsed = parse_source(Lang::Python, SOURCE).unwrap();
    let go = parsed.defs.iter().find(|d| d.name == "go").unwrap();
    let body = go.body.unwrap();
    assert_eq!(body.start_line, line_of("return {"));
    assert_eq!(&SOURCE[body.start_byte..body.start_byte + 6], "return");
    assert_eq!(go.span.end_line, line_of("return {"));
    let child = &parsed.defs[0];
    assert_eq!(child.span.start_line, line_of("class Child"));
    assert_eq!(child.span.end_line, line_of("return {"));
}

#[test]
fn calls_and_ignored_names() {
    let parsed = parse_source(Lang::Python, SOURCE).unwrap();
    let find = |name: &str, line: usize| {
        parsed
            .refs
            .iter()
            .find(|r| r.name == name && r.line == line)
            .map(|r| r.kind)
    };
    let call_line = line_of("return helper");
    assert_eq!(find("helper", call_line), Some(RefKind::Call));
    assert_eq!(find("go", call_line), Some(RefKind::Call));
    assert_eq!(find("Child", line_of("return Child")), Some(RefKind::Call));
    assert_eq!(find("Base", line_of("class Child")), Some(RefKind::Name));
    assert_eq!(
        find("dataclass", line_of("@dataclass")),
        Some(RefKind::Name)
    );
    assert!(
        parsed
            .refs
            .iter()
            .all(|r| r.name != "self" && r.name != "cls")
    );
}
