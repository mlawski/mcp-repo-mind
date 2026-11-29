//! Maps changed line ranges to the definitions they touch.

use std::collections::HashSet;

use super::diff::FileDiff;
use crate::parse::{Def, Span, SymbolKind};

/// What happened to a definition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Added,
    Modified,
    Removed,
}

impl Change {
    pub fn name(self) -> &'static str {
        match self {
            Change::Added => "added",
            Change::Modified => "modified",
            Change::Removed => "removed",
        }
    }
}

/// A definition touched by a diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedSymbol {
    pub change: Change,
    pub kind: SymbolKind,
    pub qualified: String,
    /// Lines in the new version; `None` for removed symbols.
    pub span: Option<Span>,
}

/// Indices (in source order) of the innermost definitions owning a line in `ranges`.
pub fn touched(defs: &[Def], ranges: &[(usize, usize)]) -> Vec<usize> {
    let last_line = defs.iter().map(|def| def.span.end_line).max().unwrap_or(0);
    if last_line == 0 || ranges.is_empty() {
        return Vec::new();
    }
    let mut order: Vec<usize> = (0..defs.len()).collect();
    order.sort_by_key(|&i| (defs[i].depth, i));
    let mut owner: Vec<Option<usize>> = vec![None; last_line + 1];
    for i in order {
        let span = defs[i].span;
        for slot in &mut owner[span.start_line..=span.end_line] {
            *slot = Some(i);
        }
    }
    let mut hit = vec![false; defs.len()];
    for &(first, last) in ranges {
        let last = last.min(last_line);
        if first > last {
            continue;
        }
        for i in owner[first..=last].iter().flatten() {
            hit[*i] = true;
        }
    }
    (0..defs.len()).filter(|&i| hit[i]).collect()
}

/// Classifies the definitions touched by `diff`. `old` and `new` are the
/// definitions before and after the change (`None` if that side is absent or unparsed).
pub fn changed_symbols(
    diff: &FileDiff,
    old: Option<&[Def]>,
    new: Option<&[Def]>,
) -> Vec<ChangedSymbol> {
    let old = old.unwrap_or(&[]);
    let new = new.unwrap_or(&[]);
    let old_keys: HashSet<(SymbolKind, &str)> = old.iter().map(key).collect();
    let mut seen: HashSet<(SymbolKind, &str)> = HashSet::new();
    let mut out = Vec::new();

    for i in touched(new, &diff.new_ranges()) {
        let def = &new[i];
        if !seen.insert(key(def)) {
            continue;
        }
        let change = if old_keys.contains(&key(def)) {
            Change::Modified
        } else {
            Change::Added
        };
        out.push(symbol(change, def, Some(def.span)));
    }

    for i in touched(old, &diff.old_ranges()) {
        let def = &old[i];
        if !seen.insert(key(def)) {
            continue;
        }
        match new.iter().find(|other| key(other) == key(def)) {
            Some(now) => out.push(symbol(Change::Modified, def, Some(now.span))),
            None => out.push(symbol(Change::Removed, def, None)),
        }
    }

    out.sort_by_key(|s| (s.span.is_none(), s.span.map_or(0, |span| span.start_byte)));
    out
}

fn key(def: &Def) -> (SymbolKind, &str) {
    (def.kind, def.qualified.as_str())
}

fn symbol(change: Change, def: &Def, span: Option<Span>) -> ChangedSymbol {
    ChangedSymbol {
        change,
        kind: def.kind,
        qualified: def.qualified.clone(),
        span,
    }
}
