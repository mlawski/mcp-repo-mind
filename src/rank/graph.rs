//! Weighted reference edges between files, using Aider's name heuristics.

use std::collections::HashMap;

use crate::index::Index;

/// Names at least this long and snake/kebab/camel case get a boost.
pub const SPECIFIC_NAME_LEN: usize = 8;
/// Names defined in more files than this are considered generic.
pub const GENERIC_DEFINERS: usize = 5;

/// File `from` references `name`, which file `to` defines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NameEdge<'a> {
    pub from: usize,
    pub to: usize,
    pub name: &'a str,
    pub weight: f64,
}

/// Multiplier for every reference to `name`, given how many files define it.
pub fn name_weight(name: &str, defining_files: usize) -> f64 {
    let mut weight = 1.0;
    if is_specific(name) {
        weight *= 10.0;
    }
    if name.starts_with('_') {
        weight *= 0.1;
    }
    if defining_files > GENERIC_DEFINERS {
        weight *= 0.1;
    }
    weight
}

fn is_specific(name: &str) -> bool {
    let has_alpha = name.chars().any(char::is_alphabetic);
    let snake_or_kebab = (name.contains('_') || name.contains('-')) && has_alpha;
    let camel = name.chars().any(char::is_uppercase) && name.chars().any(char::is_lowercase);
    name.chars().count() >= SPECIFIC_NAME_LEN && (snake_or_kebab || camel)
}

/// All reference edges of `index`, in deterministic order (by `from`, then name, then `to`).
/// A name's weight is shared among defining files, not multiplied by ambiguous matches.
pub fn reference_edges(index: &Index) -> Vec<NameEdge<'_>> {
    let mut definers: HashMap<&str, (Vec<usize>, f64)> = HashMap::new();
    for (name, ids) in index.names() {
        let mut files: Vec<usize> = ids
            .iter()
            .filter(|&&id| index.def(id).kind.defines_name())
            .map(|id| id.file)
            .collect();
        files.dedup();
        if !files.is_empty() {
            let weight = name_weight(name, files.len());
            definers.insert(name, (files, weight));
        }
    }

    let mut edges = Vec::new();
    for (from, file) in index.files.iter().enumerate() {
        for reference in &file.refs {
            let Some((targets, multiplier)) = definers.get(reference.name.as_str()) else {
                continue;
            };
            let weight = multiplier * f64::from(reference.count).sqrt() / targets.len() as f64;
            for &to in targets.iter().filter(|&&to| to != from) {
                edges.push(NameEdge {
                    from,
                    to,
                    name: reference.name.as_str(),
                    weight,
                });
            }
        }
    }
    edges
}
