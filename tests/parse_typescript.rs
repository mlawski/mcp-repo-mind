use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::parse::{ParsedFile, RefKind, SymbolKind, parse_source};

const SOURCE: &str = r#"import { Base } from "./base";

export interface Shape extends Base {
  area(): number;
  readonly id: string;
}

export abstract class Animal<T> implements Shape {
  abstract speak(): void;
  private name = () => {};
  area(): number {
    return compute(this.id);
  }
}

export type Id = string | number;
enum Color { Red, Green }
namespace App.Util {
  export function f(): void {}
}
declare function g(x: number): string;
export const h = async (a: number): Promise<number> => a;
"#;

const TSX: &str = r#"interface Props { title: string }

export function App({ title }: Props) {
  return <Layout title={title}><Item /></Layout>;
}
"#;

fn line_of(source: &str, needle: &str) -> usize {
    source.lines().position(|l| l.contains(needle)).unwrap() + 1
}

fn summary(parsed: &ParsedFile) -> Vec<(&str, SymbolKind, &str)> {
    parsed
        .defs
        .iter()
        .map(|d| (d.qualified.as_str(), d.kind, d.signature.as_str()))
        .collect()
}

#[test]
fn typescript_declarations() {
    let parsed = parse_source(Lang::TypeScript, SOURCE).unwrap();
    assert!(!parsed.has_errors);
    assert_eq!(
        summary(&parsed),
        [
            (
                "Shape",
                SymbolKind::Interface,
                "export interface Shape extends Base"
            ),
            ("Shape.area", SymbolKind::Method, "area(): number"),
            (
                "Animal",
                SymbolKind::Class,
                "export abstract class Animal<T> implements Shape"
            ),
            ("Animal.speak", SymbolKind::Method, "abstract speak(): void"),
            ("Animal.name", SymbolKind::Method, "private name = () =>"),
            ("Animal.area", SymbolKind::Method, "area(): number"),
            ("Id", SymbolKind::Type, "export type Id = string | number;"),
            ("Color", SymbolKind::Enum, "enum Color"),
            ("App.Util", SymbolKind::Module, "namespace App.Util"),
            (
                "App.Util.f",
                SymbolKind::Function,
                "export function f(): void"
            ),
            (
                "g",
                SymbolKind::Function,
                "declare function g(x: number): string;"
            ),
            (
                "h",
                SymbolKind::Function,
                "export const h = async (a: number): Promise<number> =>"
            ),
        ]
    );
}

#[test]
fn typescript_references() {
    let parsed = parse_source(Lang::TypeScript, SOURCE).unwrap();
    let find = |name: &str, line: usize| {
        parsed
            .refs
            .iter()
            .find(|r| r.name == name && r.line == line)
            .map(|r| r.kind)
    };
    assert_eq!(
        find("Shape", line_of(SOURCE, "implements Shape")),
        Some(RefKind::Type)
    );
    assert_eq!(
        find("Base", line_of(SOURCE, "extends Base")),
        Some(RefKind::Type)
    );
    let call_line = line_of(SOURCE, "return compute");
    assert_eq!(find("compute", call_line), Some(RefKind::Call));
    assert_eq!(find("id", call_line), Some(RefKind::Name));
}

#[test]
fn tsx_components() {
    let parsed = parse_source(Lang::Tsx, TSX).unwrap();
    assert!(!parsed.has_errors);
    assert_eq!(
        summary(&parsed),
        [
            ("Props", SymbolKind::Interface, "interface Props"),
            (
                "App",
                SymbolKind::Function,
                "export function App({ title }: Props)"
            ),
        ]
    );
    let props_ref = parsed
        .refs
        .iter()
        .find(|r| r.name == "Props" && r.line == line_of(TSX, "function App"));
    assert_eq!(props_ref.map(|r| r.kind), Some(RefKind::Type));
}
