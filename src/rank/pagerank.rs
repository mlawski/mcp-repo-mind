//! Weighted, personalized PageRank by power iteration.

/// Probability of following an edge instead of teleporting.
pub const DAMPING: f64 = 0.85;
pub const MAX_ITERATIONS: usize = 100;
/// Stop when the L1 change between iterations drops below this.
pub const TOLERANCE: f64 = 1e-10;

/// A weighted directed edge between node indices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub weight: f64,
}

/// Scores `nodes` nodes; the result sums to 1 (empty for zero nodes).
///
/// `personalization` holds non-negative teleport weights, normalized here.
/// `None`, a wrong length, or all zeros means uniform teleport.
pub fn pagerank(nodes: usize, edges: &[Edge], personalization: Option<&[f64]>) -> Vec<f64> {
    if nodes == 0 {
        return Vec::new();
    }
    let teleport = teleport_vector(nodes, personalization);
    let edges: Vec<Edge> = edges
        .iter()
        .copied()
        .filter(|e| e.from < nodes && e.to < nodes && e.weight.is_finite() && e.weight > 0.0)
        .collect();
    let mut out_weight = vec![0.0; nodes];
    for edge in &edges {
        out_weight[edge.from] += edge.weight;
    }

    let mut rank = teleport.clone();
    for _ in 0..MAX_ITERATIONS {
        let dangling: f64 = rank
            .iter()
            .zip(&out_weight)
            .filter(|(_, out)| **out <= 0.0)
            .map(|(r, _)| r)
            .sum();
        let base = 1.0 - DAMPING + DAMPING * dangling;
        let mut next: Vec<f64> = teleport.iter().map(|t| base * t).collect();
        for edge in &edges {
            next[edge.to] += DAMPING * rank[edge.from] * edge.weight / out_weight[edge.from];
        }
        let change: f64 = next.iter().zip(&rank).map(|(a, b)| (a - b).abs()).sum();
        rank = next;
        if change < TOLERANCE {
            break;
        }
    }
    rank
}

fn teleport_vector(nodes: usize, personalization: Option<&[f64]>) -> Vec<f64> {
    let uniform = || vec![1.0 / nodes as f64; nodes];
    let Some(weights) = personalization.filter(|w| w.len() == nodes) else {
        return uniform();
    };
    let clean: Vec<f64> = weights
        .iter()
        .map(|&w| if w.is_finite() && w > 0.0 { w } else { 0.0 })
        .collect();
    let total: f64 = clean.iter().sum();
    if total <= 0.0 {
        return uniform();
    }
    clean.into_iter().map(|w| w / total).collect()
}
