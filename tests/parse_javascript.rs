use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::parse::{RefKind, SymbolKind, parse_source};

const SOURCE: &str = r#"import { run } from "./run.js";

export default class Store extends Base {
  static create() {
    return new Store();
  }
  #secret() {}
  handle = () => {
    this.items.push(run());
  };
}

export const add = (a, b) => a + b;
const f = function () {}, g = async () => { await run(); };
export function* walk(tree) {}
let count = 1;
const view = () => <div className="x">{count}</div>;
"#;

fn line_of(needle: &str) -> usize {
    SOURCE.lines().position(|l| l.contains(needle)).unwrap() + 1
}

#[test]
fn functions_classes_and_methods() {
    let parsed = parse_source(Lang::JavaScript, SOURCE).unwrap();
    assert!(!parsed.has_errors);
    let defs: Vec<(&str, SymbolKind, &str)> = parsed
        .defs
        .iter()
        .map(|d| (d.qualified.as_str(), d.kind, d.signature.as_str()))
        .collect();
    assert_eq!(
        defs,
        [
            (
                "Store",
                SymbolKind::Class,
                "export default class Store extends Base"
            ),
            ("Store.create", SymbolKind::Method, "static create()"),
            ("Store.#secret", SymbolKind::Method, "#secret()"),
            ("Store.handle", SymbolKind::Method, "handle = () =>"),
            ("add", SymbolKind::Function, "export const add = (a, b) =>"),
            ("f", SymbolKind::Function, "const f = function ()"),
            ("g", SymbolKind::Function, "g = async () =>"),
            ("walk", SymbolKind::Function, "export function* walk(tree)"),
            ("view", SymbolKind::Function, "const view = () =>"),
        ]
    );
}

#[test]
fn declarators_on_one_line_are_siblings() {
    let parsed = parse_source(Lang::JavaScript, SOURCE).unwrap();
    let line = line_of("const f = function");
    let on_line: Vec<_> = parsed
        .defs
        .iter()
        .filter(|d| d.span.start_line == line)
        .collect();
    assert_eq!(on_line.len(), 2);
    assert!(on_line.iter().all(|d| d.parent.is_none()));
}

#[test]
fn calls_members_and_constructors() {
    let parsed = parse_source(Lang::JavaScript, SOURCE).unwrap();
    let find = |name: &str, line: usize| {
        parsed
            .refs
            .iter()
            .find(|r| r.name == name && r.line == line)
            .map(|r| r.kind)
    };
    let push_line = line_of("this.items.push");
    assert_eq!(find("push", push_line), Some(RefKind::Call));
    assert_eq!(find("run", push_line), Some(RefKind::Call));
    assert_eq!(find("items", push_line), Some(RefKind::Name));
    assert_eq!(find("Store", line_of("new Store")), Some(RefKind::Call));
    assert_eq!(find("Base", line_of("extends Base")), Some(RefKind::Name));
    assert_eq!(find("create", line_of("static create")), None);
}
