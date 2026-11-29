use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::parse::{RefKind, SymbolKind, parse_source};

const SOURCE: &str = r#"#include <stdio.h>
#ifndef DEMO_H
#define DEMO_H
#define LIMIT 10
#define MAX(a, b) \
    ((a) > (b) ? (a) : (b))

typedef struct node_s {
    int value;
    struct node_s *next;
} node_t;

typedef enum { MODE_A, MODE_B } mode_t;
typedef unsigned long size_type;

struct point { int x; int y; };
union number { int i; float f; };

static char *dup(const char *s) {
    return strdup(s);
}

int sum(int a, int b);

int main(void) {
    node_t *n = make_node(LIMIT);
    printf("%d\n", sum(n->value, MAX(1, 2)));
    n->ops.run(n);
    return 0;
}
#endif
"#;

fn line_of(needle: &str) -> usize {
    SOURCE.lines().position(|l| l.contains(needle)).unwrap() + 1
}

#[test]
fn functions_types_and_macros() {
    let parsed = parse_source(Lang::C, SOURCE).unwrap();
    assert!(!parsed.has_errors);
    let defs: Vec<(&str, SymbolKind, &str)> = parsed
        .defs
        .iter()
        .map(|d| (d.qualified.as_str(), d.kind, d.signature.as_str()))
        .collect();
    assert_eq!(
        defs,
        [
            ("LIMIT", SymbolKind::Const, "#define LIMIT 10"),
            ("MAX", SymbolKind::Macro, "#define MAX(a, b)"),
            ("node_t", SymbolKind::Struct, "typedef struct node_s"),
            ("mode_t", SymbolKind::Enum, "typedef enum"),
            (
                "size_type",
                SymbolKind::Type,
                "typedef unsigned long size_type;"
            ),
            ("point", SymbolKind::Struct, "struct point"),
            ("number", SymbolKind::Union, "union number"),
            (
                "dup",
                SymbolKind::Function,
                "static char *dup(const char *s)"
            ),
            ("sum", SymbolKind::Function, "int sum(int a, int b);"),
            ("main", SymbolKind::Function, "int main(void)"),
        ]
    );
}

#[test]
fn spans_of_multiline_definitions() {
    let parsed = parse_source(Lang::C, SOURCE).unwrap();
    let node = parsed.defs.iter().find(|d| d.name == "node_t").unwrap();
    assert_eq!(node.span.start_line, line_of("typedef struct node_s"));
    assert_eq!(node.span.end_line, line_of("} node_t;"));
    let limit = parsed.defs.iter().find(|d| d.name == "LIMIT").unwrap();
    assert_eq!(limit.span.end_line, limit.span.start_line);
}

#[test]
fn calls_through_fields_and_macros() {
    let parsed = parse_source(Lang::C, SOURCE).unwrap();
    let find = |name: &str, line: usize| {
        parsed
            .refs
            .iter()
            .find(|r| r.name == name && r.line == line)
            .map(|r| r.kind)
    };
    let printf_line = line_of("printf(");
    assert_eq!(find("printf", printf_line), Some(RefKind::Call));
    assert_eq!(find("sum", printf_line), Some(RefKind::Call));
    assert_eq!(find("MAX", printf_line), Some(RefKind::Call));
    assert_eq!(find("value", printf_line), Some(RefKind::Name));
    assert_eq!(find("run", line_of("n->ops.run")), Some(RefKind::Call));
    assert_eq!(find("node_t", line_of("make_node")), Some(RefKind::Type));
    assert_eq!(find("LIMIT", line_of("make_node")), Some(RefKind::Name));
}
