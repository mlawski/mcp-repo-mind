//! Two-stage ranking: PageRank over files, then rank shares per definition.

use std::collections::HashMap;

use super::graph::reference_edges;
use super::pagerank::{Edge, pagerank};
use crate::index::{DefId, Index, in_scope};

/// Fraction of a file's rank spread evenly over all of its definitions.
pub const FILE_SHARE: f64 = 0.1;

/// A definition with its importance score.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RankedDef {
    pub id: DefId,
    pub score: f64,
}

/// Ranking of one index snapshot for one scope.
#[derive(Clone, Debug, Default)]
pub struct Ranking {
    /// `Index::generation` this ranking was computed from.
    pub generation: u64,
    /// Root-relative path used for personalization (`""` = whole repo).
    pub scope: String,
    /// PageRank per file, in `Index::files` order; sums to 1.
    pub file_scores: Vec<f64>,
    /// All definitions, best first.
    pub symbols: Vec<RankedDef>,
}

/// Ranks every file and definition of `index`, personalized towards `scope`.
pub fn rank(index: &Index, scope: &str) -> Ranking {
    let nodes = index.files.len();
    let edges = reference_edges(index);
    let file_edges: Vec<Edge> = edges
        .iter()
        .map(|e| Edge {
            from: e.from,
            to: e.to,
            weight: e.weight,
        })
        .collect();
    let personalization: Vec<f64> = index
        .files
        .iter()
        .map(|file| if in_scope(&file.rel, scope) { 1.0 } else { 0.0 })
        .collect();
    let file_scores = pagerank(nodes, &file_edges, Some(&personalization));

    let mut out_weight = vec![0.0; nodes];
    for edge in &edges {
        out_weight[edge.from] += edge.weight;
    }
    let mut by_target: HashMap<(usize, &str), f64> = HashMap::new();
    for edge in &edges {
        let share = file_scores[edge.from] * edge.weight / out_weight[edge.from];
        *by_target.entry((edge.to, edge.name)).or_insert(0.0) += share;
    }

    let mut symbols = Vec::with_capacity(index.symbol_count());
    for (file_index, file) in index.files.iter().enumerate() {
        if file.defs.is_empty() {
            continue;
        }
        let floor = file_scores[file_index] * FILE_SHARE / file.defs.len() as f64;
        for (def_index, def) in file.defs.iter().enumerate() {
            let referenced = by_target
                .get(&(file_index, def.name.as_str()))
                .copied()
                .unwrap_or(0.0);
            symbols.push(RankedDef {
                id: DefId {
                    file: file_index,
                    def: def_index,
                },
                score: referenced + floor,
            });
        }
    }
    symbols.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.id.cmp(&b.id)));

    Ranking {
        generation: index.generation,
        scope: scope.to_string(),
        file_scores,
        symbols,
    }
}
