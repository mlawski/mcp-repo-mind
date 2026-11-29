mod common;

use mcp_repo_mind::rank::{NameEdge, name_weight, reference_edges};

#[test]
fn name_weights_follow_aider_heuristics() {
    assert_eq!(name_weight("helper", 1), 1.0);
    assert_eq!(name_weight("parse_source", 1), 10.0);
    assert_eq!(name_weight("buildRegistry", 1), 10.0);
    assert_eq!(name_weight("ALLCAPSNAME", 1), 1.0);
    assert_eq!(name_weight("a_b", 1), 1.0);
    assert!((name_weight("_private_helper", 1) - 1.0).abs() < 1e-12);
    assert!((name_weight("new", 6) - 0.1).abs() < 1e-12);
    assert_eq!(name_weight("new", 5), 1.0);
}

#[test]
fn edges_point_from_users_to_definers() {
    let index = common::index_of(&[
        (
            "src/util.rs",
            "pub fn helper() {}\npub fn parse_source() {}\n",
        ),
        (
            "src/main.rs",
            "fn main() {\n    helper();\n    helper();\n    parse_source();\n    local();\n    let _w = Widget;\n}\nfn local() {}\n",
        ),
        ("src/widget.rs", "pub struct Widget;\n"),
        ("src/ext.rs", "impl Widget {}\n"),
    ]);
    let edges: Vec<(usize, usize, &str)> = reference_edges(&index)
        .iter()
        .map(|e| (e.from, e.to, e.name))
        .collect();
    assert_eq!(
        edges,
        [
            (0, 3, "Widget"),
            (1, 3, "Widget"),
            (1, 2, "helper"),
            (1, 2, "parse_source"),
        ]
    );

    let weight_of = |name: &str| -> f64 {
        reference_edges(&index)
            .iter()
            .filter(|e: &&NameEdge<'_>| e.from == 1 && e.name == name)
            .map(|e| e.weight)
            .sum()
    };
    assert!((weight_of("helper") - 2f64.sqrt()).abs() < 1e-12);
    assert!((weight_of("parse_source") - 10.0).abs() < 1e-12);
    assert!((weight_of("Widget") - 1.0).abs() < 1e-12);
}

#[test]
fn every_definer_gets_an_edge() {
    let index = common::index_of(&[
        ("a.py", "def run():\n    pass\n"),
        ("b.py", "def run():\n    pass\n"),
        ("c.py", "run()\n"),
    ]);
    let edges: Vec<(usize, usize)> = reference_edges(&index)
        .iter()
        .map(|e| (e.from, e.to))
        .collect();
    assert_eq!(edges, [(2, 0), (2, 1)]);
}
