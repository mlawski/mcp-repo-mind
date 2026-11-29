//! Builds the ordered definition tree from raw query matches.

use super::model::{Def, Span, SymbolKind};

/// A definition straight from a tag-query match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawDef {
    pub name: String,
    pub kind: SymbolKind,
    pub span: Span,
    pub body: Option<Span>,
    /// Explicit enclosing name from the query, e.g. a Go method receiver type.
    pub scope: Option<String>,
    pub signature: String,
}

/// Sorts, merges duplicates, splits scoped names and links parents.
pub fn nest(raw: Vec<RawDef>, scope_sep: &str) -> Vec<Def> {
    let mut items: Vec<RawDef> = raw
        .into_iter()
        .filter_map(|def| split_scope(def, scope_sep))
        .collect();
    items.sort_by(|a, b| {
        a.span
            .start_byte
            .cmp(&b.span.start_byte)
            .then(b.span.end_byte.cmp(&a.span.end_byte))
            .then_with(|| a.name.cmp(&b.name))
    });

    let mut defs: Vec<Def> = Vec::with_capacity(items.len());
    let mut stack: Vec<usize> = Vec::new();
    for item in merge_duplicates(items) {
        while let Some(&top) = stack.last() {
            if strictly_contains(&defs[top].span, &item.span) {
                break;
            }
            stack.pop();
        }
        let parent = stack.last().copied();
        if let Some(p) = parent
            && item.body.is_some()
            && defs[p].body == item.body
        {
            continue;
        }

        let mut kind = item.kind;
        if kind == SymbolKind::Function && parent.is_some_and(|p| defs[p].kind.holds_methods()) {
            kind = SymbolKind::Method;
        }
        let mut parts: Vec<&str> = Vec::with_capacity(3);
        if let Some(p) = parent {
            parts.push(&defs[p].qualified);
        }
        if let Some(scope) = &item.scope {
            parts.push(scope);
        }
        parts.push(&item.name);
        let qualified = parts.join(scope_sep);

        defs.push(Def {
            name: item.name,
            qualified,
            kind,
            span: item.span,
            body: item.body,
            signature: item.signature,
            parent,
            depth: stack.len(),
        });
        stack.push(defs.len() - 1);
    }
    defs
}

/// `a::B::c` -> name `c`, scope `a::B` (appended to any explicit scope).
fn split_scope(mut def: RawDef, scope_sep: &str) -> Option<RawDef> {
    let name = def.name.trim();
    if name.is_empty() {
        return None;
    }
    if let Some((scope, last)) = name.rsplit_once(scope_sep) {
        if last.is_empty() {
            return None;
        }
        let scope = scope.trim_start_matches(scope_sep);
        if !scope.is_empty() {
            def.scope = Some(match def.scope.take() {
                Some(outer) => format!("{outer}{scope_sep}{scope}"),
                None => scope.to_string(),
            });
        }
        def.name = last.to_string();
    } else {
        def.name = name.to_string();
    }
    Some(def)
}

/// Merges adjacent items with the same start, end and name (input is sorted).
fn merge_duplicates(items: Vec<RawDef>) -> Vec<RawDef> {
    let mut out: Vec<RawDef> = Vec::with_capacity(items.len());
    for item in items {
        if let Some(last) = out.last_mut()
            && last.span.start_byte == item.span.start_byte
            && last.span.end_byte == item.span.end_byte
            && last.name == item.name
        {
            if last.body.is_none() && item.body.is_some() {
                last.kind = item.kind;
                last.body = item.body;
                last.signature = item.signature;
            }
            if last.scope.is_none() {
                last.scope = item.scope;
            }
            continue;
        }
        out.push(item);
    }
    out
}

fn strictly_contains(outer: &Span, inner: &Span) -> bool {
    outer.start_byte <= inner.start_byte
        && inner.end_byte <= outer.end_byte
        && (outer.start_byte, outer.end_byte) != (inner.start_byte, inner.end_byte)
}
