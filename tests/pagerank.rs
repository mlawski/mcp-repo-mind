use mcp_repo_mind::rank::{Edge, pagerank};

fn edge(from: usize, to: usize, weight: f64) -> Edge {
    Edge { from, to, weight }
}

fn assert_sums_to_one(scores: &[f64]) {
    let total: f64 = scores.iter().sum();
    assert!((total - 1.0).abs() < 1e-9, "sum = {total}");
}

#[test]
fn empty_and_edgeless_graphs() {
    assert!(pagerank(0, &[], None).is_empty());
    let scores = pagerank(4, &[], None);
    assert_sums_to_one(&scores);
    for score in scores {
        assert!((score - 0.25).abs() < 1e-12);
    }
}

#[test]
fn rank_flows_along_edges() {
    let chain = pagerank(3, &[edge(0, 1, 1.0), edge(1, 2, 1.0)], None);
    assert_sums_to_one(&chain);
    assert!(chain[2] > chain[1] && chain[1] > chain[0], "{chain:?}");

    let star = pagerank(
        4,
        &[edge(1, 0, 1.0), edge(2, 0, 1.0), edge(3, 0, 1.0)],
        None,
    );
    assert_sums_to_one(&star);
    assert!(star[1..].iter().all(|&s| star[0] > 2.0 * s), "{star:?}");
}

#[test]
fn heavier_edges_carry_more_rank() {
    let scores = pagerank(3, &[edge(0, 1, 9.0), edge(0, 2, 1.0)], None);
    assert_sums_to_one(&scores);
    assert!(scores[1] > scores[2], "{scores:?}");
}

#[test]
fn personalization_biases_teleport() {
    let scores = pagerank(2, &[], Some(&[3.0, 1.0]));
    assert!((scores[0] - 0.75).abs() < 1e-9, "{scores:?}");
    assert!((scores[1] - 0.25).abs() < 1e-9, "{scores:?}");

    let wrong_length = pagerank(2, &[], Some(&[1.0]));
    assert!((wrong_length[0] - 0.5).abs() < 1e-12);
    let all_zero = pagerank(2, &[], Some(&[0.0, 0.0]));
    assert!((all_zero[1] - 0.5).abs() < 1e-12);
}

#[test]
fn invalid_edges_are_ignored() {
    let bad = [
        edge(0, 99, 1.0),
        edge(99, 0, 1.0),
        edge(0, 1, -1.0),
        edge(1, 0, f64::NAN),
        edge(1, 0, f64::INFINITY),
    ];
    let scores = pagerank(2, &bad, None);
    assert_sums_to_one(&scores);
    assert!((scores[0] - 0.5).abs() < 1e-12, "{scores:?}");
}
