mod common;

use mcp_repo_mind::index::{DefId, Index};
use mcp_repo_mind::rank::{RankedDef, Ranking, rank};
use mcp_repo_mind::render::{DEFAULT_MAP_TOKENS, estimate_tokens, render_repo_map};

fn def_id(index: &Index, name: &str) -> DefId {
    index.defs_named(name)[0]
}

fn manual_ranking(index: &Index, file_scores: Vec<f64>, best_first: &[&str]) -> Ranking {
    let symbols = best_first
        .iter()
        .enumerate()
        .map(|(i, name)| RankedDef {
            id: def_id(index, name),
            score: 1.0 / (i + 1) as f64,
        })
        .collect();
    Ranking {
        generation: index.generation,
        scope: String::new(),
        file_scores,
        symbols,
    }
}

fn two_files() -> (Index, Ranking) {
    let index = common::index_of(&[
        (
            "app/a.py",
            "def alpha_one():\n    pass\n\ndef alpha_two():\n    pass\n",
        ),
        ("lib/b.py", "def beta():\n    pass\n"),
    ]);
    let ranking = manual_ranking(&index, vec![0.2, 0.8], &["alpha_two", "beta", "alpha_one"]);
    (index, ranking)
}

#[test]
fn files_by_score_and_defs_in_source_order() {
    let (index, ranking) = two_files();
    let expected = "\
Repo map: 3 of 3 symbols in 2 files
lib/b.py:
  L1-2: def beta()
app/a.py:
  L1-2: def alpha_one()
  L4-5: def alpha_two()
";
    assert_eq!(render_repo_map(&index, &ranking, "", usize::MAX), expected);
}

#[test]
fn selected_method_shows_its_enclosing_impl() {
    let source = "\
pub struct Point {
    x: i32,
}

impl Point {
    pub fn new(x: i32) -> Self {
        Point { x }
    }
}
";
    let index = common::index_of(&[("src/geo.rs", source)]);
    let ranking = manual_ranking(&index, vec![1.0], &["new"]);
    let expected = "\
Repo map: 1 of 1 symbol in 1 file
src/geo.rs:
  L5-9: impl Point
    L6-8: pub fn new(x: i32) -> Self
";
    assert_eq!(render_repo_map(&index, &ranking, "", 1000), expected);
}

#[test]
fn budget_keeps_the_best_prefix() {
    let (index, ranking) = two_files();
    let full = render_repo_map(&index, &ranking, "", usize::MAX);
    let budget = estimate_tokens(&full) - 1;
    let map = render_repo_map(&index, &ranking, "", budget);
    assert!(estimate_tokens(&map) <= budget);
    assert!(
        map.starts_with("Repo map: 2 of 3 symbols in 2 files\n"),
        "{map}"
    );
    assert!(map.contains("alpha_two"));
    assert!(map.contains("beta"));
    assert!(!map.contains("alpha_one"));
}

#[test]
fn tiny_budget_returns_only_the_header() {
    let (index, ranking) = two_files();
    assert_eq!(
        render_repo_map(&index, &ranking, "", 1),
        "Repo map: 0 of 3 symbols in 0 files\n"
    );
}

#[test]
fn scope_filters_symbols() {
    let (index, ranking) = two_files();
    assert_eq!(
        render_repo_map(&index, &ranking, "lib", usize::MAX),
        "Repo map: 1 of 1 symbol in 1 file\nlib/b.py:\n  L1-2: def beta()\n"
    );
    assert_eq!(
        render_repo_map(&index, &ranking, "nowhere", usize::MAX),
        "No definitions indexed under 'nowhere'.\n"
    );
}

#[test]
fn empty_index_has_a_clear_message() {
    assert_eq!(
        render_repo_map(
            &Index::default(),
            &Ranking::default(),
            "",
            DEFAULT_MAP_TOKENS
        ),
        "No definitions indexed.\n"
    );
}

#[test]
fn real_ranking_keeps_the_most_referenced_definition() {
    let index = common::index_of(&[
        (
            "core.py",
            "def parse_config():\n    pass\n\ndef unused_thing():\n    pass\n",
        ),
        ("a.py", "parse_config()\n"),
        ("b.py", "parse_config()\n"),
        ("c.py", "parse_config()\n"),
    ]);
    let ranking = rank(&index, "");
    let full = render_repo_map(&index, &ranking, "", DEFAULT_MAP_TOKENS);
    assert!(full.contains("core.py:\n"));
    assert!(full.contains("unused_thing"));

    let tight = render_repo_map(&index, &ranking, "", estimate_tokens(&full) - 1);
    assert!(tight.contains("L1-2: def parse_config()"), "{tight}");
    assert!(!tight.contains("unused_thing"));
}
