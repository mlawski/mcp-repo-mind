//! Ranked repository map: the most important definitions within a token budget.

use std::collections::{BTreeMap, BTreeSet};

use super::text::{estimate_tokens, line_label};
use crate::index::{DefId, Index, in_scope};
use crate::rank::Ranking;

/// Default budget, the same as Aider's `--map-tokens`.
pub const DEFAULT_MAP_TOKENS: usize = 1024;

/// Renders the best-ranked definitions under `scope` that fit `max_tokens`.
pub fn render_repo_map(index: &Index, ranking: &Ranking, scope: &str, max_tokens: usize) -> String {
    let candidates: Vec<DefId> = ranking
        .symbols
        .iter()
        .map(|ranked| ranked.id)
        .filter(|id| {
            index
                .files
                .get(id.file)
                .is_some_and(|file| id.def < file.defs.len() && in_scope(&file.rel, scope))
        })
        .collect();
    if candidates.is_empty() {
        return if scope.is_empty() {
            "No definitions indexed.\n".to_string()
        } else {
            format!("No definitions indexed under '{scope}'.\n")
        };
    }

    let total = candidates.len();
    let mut best = render_selection(index, ranking, &[], total);
    let (mut low, mut high) = (0, total);
    while low < high {
        let mid = low + (high - low).div_ceil(2);
        let text = render_selection(index, ranking, &candidates[..mid], total);
        if estimate_tokens(&text) <= max_tokens {
            low = mid;
            best = text;
        } else {
            high = mid - 1;
        }
    }
    best
}

/// Renders `selected` plus their ancestors, grouped by file.
fn render_selection(index: &Index, ranking: &Ranking, selected: &[DefId], total: usize) -> String {
    let mut by_file: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for id in selected {
        let defs = &index.files[id.file].defs;
        let shown = by_file.entry(id.file).or_default();
        let mut next = Some(id.def);
        while let Some(def) = next {
            if !shown.insert(def) {
                break;
            }
            next = defs[def].parent;
        }
    }
    let score = |file: usize| ranking.file_scores.get(file).copied().unwrap_or(0.0);
    let mut files: Vec<usize> = by_file.keys().copied().collect();
    files.sort_by(|&a, &b| score(b).total_cmp(&score(a)).then(a.cmp(&b)));

    let mut out = format!(
        "Repo map: {} of {} in {}\n",
        selected.len(),
        counted(total, "symbol"),
        counted(files.len(), "file")
    );
    for file in files {
        let entry = &index.files[file];
        out.push_str(&entry.rel);
        out.push_str(":\n");
        for &def_index in &by_file[&file] {
            let def = &entry.defs[def_index];
            let indent = "  ".repeat(def.depth + 1);
            out.push_str(&format!(
                "{indent}{}: {}\n",
                line_label(&def.span),
                def.signature
            ));
        }
    }
    out
}

/// `counted(1, "file")` = `"1 file"`, `counted(2, "file")` = `"2 files"`.
fn counted(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("{n} {noun}")
    } else {
        format!("{n} {noun}s")
    }
}
