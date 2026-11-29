use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::parse::parse_source;
use mcp_repo_mind::render::render_skeleton;

fn skeleton(rel: &str, lang: Lang, source: &str) -> String {
    let parsed = parse_source(lang, source).expect("parses");
    render_skeleton(rel, lang, source, &parsed)
}

#[test]
fn rust_skeleton() {
    let source = "\
//! Demo.
pub struct Point {
    pub x: i32,
    pub y: i32,
}

pub trait Shape {
    fn area(&self) -> f64;
}

impl Point {
    pub fn new(x: i32, y: i32) -> Self {
        Point { x, y }
    }
}

pub fn main() {
    let _p = Point::new(1, 2);
}
";
    let expected = "\
src/geo.rs (rust, 19 lines)
L2-5: pub struct Point {
    pub x: i32,
    pub y: i32,
}
L7-9: pub trait Shape
  L8: fn area(&self) -> f64;
L11-15: impl Point
  L12-14: pub fn new(x: i32, y: i32) -> Self { ... }
L17-19: pub fn main() { ... }
";
    assert_eq!(skeleton("src/geo.rs", Lang::Rust, source), expected);
}

#[test]
fn nested_data_is_reindented() {
    let source = "mod inner {\n    pub struct Pair {\n        a: u8,\n    }\n}\n";
    let expected = "\
lib.rs (rust, 5 lines)
L1-5: mod inner
  L2-4: pub struct Pair {
      a: u8,
  }
";
    assert_eq!(skeleton("lib.rs", Lang::Rust, source), expected);
}

#[test]
fn python_skeleton() {
    let source = "\
import os


class Store(Base):
    \"\"\"Keeps items.\"\"\"

    def add(self, item):
        self.items.append(item)

    def size(self):
        return len(self.items)


def helper(x):
    return {\"x\": x}
";
    let expected = "\
app/store.py (python, 15 lines)
L4-11: class Store(Base)
  L7-8: def add(self, item): ...
  L10-11: def size(self): ...
L14-15: def helper(x): ...
";
    assert_eq!(skeleton("app/store.py", Lang::Python, source), expected);
}

#[test]
fn typescript_skeleton() {
    let source = "\
export interface Shape {
  area(): number;
}

export const double = (n: number): number => n * 2;

export class Box {
  constructor(private size: number) {}
}
";
    let expected = "\
web/box.ts (typescript, 9 lines)
L1-3: export interface Shape {
  area(): number;
}
L5: export const double = (n: number): number => ...
L7-9: export class Box
  L8: constructor(private size: number) { ... }
";
    assert_eq!(skeleton("web/box.ts", Lang::TypeScript, source), expected);
}

#[test]
fn empty_and_broken_files() {
    assert_eq!(
        skeleton("a.py", Lang::Python, "x = 1\n"),
        "a.py (python, 1 lines)\n(no definitions)\n"
    );
    let broken = skeleton("b.rs", Lang::Rust, "fn ok() {}\nfn broken( {\n");
    assert!(
        broken.starts_with("b.rs (rust, 2 lines, has syntax errors)\n"),
        "{broken}"
    );
    assert!(broken.contains("L1: fn ok() { ... }"), "{broken}");
}
