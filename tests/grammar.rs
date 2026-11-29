use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::lang::grammar::language;
use tree_sitter::Parser;

#[test]
fn every_grammar_parses_a_snippet() {
    let samples = [
        (Lang::Rust, "fn main() { let x = 1; }"),
        (Lang::Python, "def f(x):\n    return x\n"),
        (Lang::JavaScript, "function f(a) { return a; }"),
        (
            Lang::TypeScript,
            "function f(a: number): number { return a; }",
        ),
        (Lang::Tsx, "const A = () => <div>hi</div>;"),
        (Lang::C, "int main(void) { return 0; }"),
        (Lang::Cpp, "namespace a { class B { void c(); }; }"),
        (Lang::Go, "package main\nfunc main() {}\n"),
    ];
    for (lang, source) in samples {
        let mut parser = Parser::new();
        parser.set_language(&language(lang)).unwrap();
        let tree = parser.parse(source, None).unwrap();
        let root = tree.root_node();
        assert!(!root.has_error(), "{lang:?}: {}", root.to_sexp());
    }
}
