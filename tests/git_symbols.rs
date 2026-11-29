use mcp_repo_mind::git::{ChangedSymbol, FileDiff, FileStatus, Hunk, changed_symbols, touched};
use mcp_repo_mind::lang::Lang;
use mcp_repo_mind::parse::{Def, parse_source};
use mcp_repo_mind::render::line_label;

fn defs(lang: Lang, source: &str) -> Vec<Def> {
    parse_source(lang, source).expect("parses").defs
}

fn diff(status: FileStatus, hunks: &[(usize, usize, usize, usize)]) -> FileDiff {
    FileDiff {
        path: "x".to_string(),
        old_path: None,
        status,
        binary: false,
        hunks: hunks
            .iter()
            .map(|&(old_start, old_lines, new_start, new_lines)| Hunk {
                old_start,
                old_lines,
                new_start,
                new_lines,
            })
            .collect(),
    }
}

fn describe(symbols: &[ChangedSymbol]) -> Vec<String> {
    symbols
        .iter()
        .map(|s| {
            let lines = s.span.map_or("-".to_string(), |span| line_label(&span));
            format!(
                "{} {} {} {lines}",
                s.change.name(),
                s.kind.name(),
                s.qualified
            )
        })
        .collect()
}

fn names(defs: &[Def], indices: &[usize]) -> Vec<String> {
    indices.iter().map(|&i| defs[i].qualified.clone()).collect()
}

const OLD_PY: &str = "\
def keep():
    return 1

def change():
    return 2

def gone():
    return 3
";

const NEW_PY: &str = "\
def keep():
    return 1

def change():
    return 20

def fresh():
    return 4
";

#[test]
fn modified_added_and_removed_in_one_diff() {
    let old = defs(Lang::Python, OLD_PY);
    let new = defs(Lang::Python, NEW_PY);
    let diff = diff(FileStatus::Modified, &[(5, 1, 5, 1), (7, 2, 7, 2)]);
    assert_eq!(
        describe(&changed_symbols(&diff, Some(&old), Some(&new))),
        vec![
            "modified function change L4-5",
            "added function fresh L7-8",
            "removed function gone -",
        ]
    );
}

const CLASS_PY: &str = "\
class Store:
    def get(self):
        return 1

    def put(self):
        pass
";

#[test]
fn each_line_belongs_to_its_innermost_definition() {
    let defs = defs(Lang::Python, CLASS_PY);
    assert_eq!(names(&defs, &touched(&defs, &[(3, 3)])), vec!["Store.get"]);
    assert_eq!(names(&defs, &touched(&defs, &[(4, 4)])), vec!["Store"]);
    assert_eq!(
        names(&defs, &touched(&defs, &[(3, 3), (6, 6)])),
        vec!["Store.get", "Store.put"]
    );
    assert_eq!(
        names(&defs, &touched(&defs, &[(1, 6)])),
        vec!["Store", "Store.get", "Store.put"]
    );
    assert!(touched(&defs, &[(20, 30)]).is_empty());
    assert!(touched(&defs, &[]).is_empty());
    assert!(touched(&[], &[(1, 3)]).is_empty());
}

#[test]
fn deleting_lines_inside_a_body_modifies_it() {
    let old = defs(
        Lang::Python,
        "def f():\n    a = 1\n    b = 2\n    return a\n",
    );
    let new = defs(Lang::Python, "def f():\n    a = 1\n    return a\n");
    let diff = diff(FileStatus::Modified, &[(3, 1, 2, 0)]);
    assert_eq!(
        describe(&changed_symbols(&diff, Some(&old), Some(&new))),
        vec!["modified function f L1-3"]
    );
}

#[test]
fn whole_file_additions_and_deletions() {
    let file = defs(Lang::Python, CLASS_PY);
    let added = diff(FileStatus::Added, &[(0, 0, 1, 6)]);
    assert_eq!(
        describe(&changed_symbols(&added, None, Some(&file))),
        vec![
            "added class Store L1-6",
            "added method Store.get L2-3",
            "added method Store.put L5-6",
        ]
    );
    let deleted = diff(FileStatus::Deleted, &[(1, 6, 0, 0)]);
    assert_eq!(
        describe(&changed_symbols(&deleted, Some(&file), None)),
        vec![
            "removed class Store -",
            "removed method Store.get -",
            "removed method Store.put -",
        ]
    );
}

#[test]
fn a_rename_is_an_addition_plus_a_removal() {
    let old = defs(Lang::Python, "def before():\n    pass\n");
    let new = defs(Lang::Python, "def after():\n    pass\n");
    let diff = diff(FileStatus::Modified, &[(1, 1, 1, 1)]);
    assert_eq!(
        describe(&changed_symbols(&diff, Some(&old), Some(&new))),
        vec!["added function after L1-2", "removed function before -"]
    );
}

#[test]
fn rust_methods_use_qualified_names() {
    let old = "\
pub struct Server;

impl Server {
    pub fn start(&self) {}

    pub fn stop(&self) {}
}
";
    let new = old.replace(
        "pub fn stop(&self) {}",
        "pub fn stop(&self) {\n        drop(self);\n    }",
    );
    let diff = diff(FileStatus::Modified, &[(6, 1, 6, 3)]);
    assert_eq!(
        describe(&changed_symbols(
            &diff,
            Some(&defs(Lang::Rust, old)),
            Some(&defs(Lang::Rust, &new))
        )),
        vec!["modified method Server::stop L6-8"]
    );
}
