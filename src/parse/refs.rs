//! Identifier references collected from a syntax tree.

use std::collections::HashSet;

use tree_sitter::Node;

use super::model::{Ref, RefKind};
use crate::lang::spec::LangSpec;

/// Shortest identifier (in bytes) worth recording.
pub const MIN_REF_LEN: usize = 2;

/// Calls `visit` on `root` and every descendant, in source order.
pub fn walk_tree<'t>(root: Node<'t>, mut visit: impl FnMut(Node<'t>)) {
    let mut cursor = root.walk();
    'walk: loop {
        visit(cursor.node());
        if cursor.goto_first_child() {
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                break 'walk;
            }
        }
    }
}

/// Collects identifier leaves that are not definition names.
///
/// `def_names` and `calls` hold the start bytes of definition-name nodes and
/// call-position identifiers.
pub fn collect_refs(
    root: Node<'_>,
    source: &[u8],
    spec: &LangSpec,
    def_names: &HashSet<usize>,
    calls: &HashSet<usize>,
) -> Vec<Ref> {
    let mut refs = Vec::new();
    let mut seen: HashSet<(String, usize, usize)> = HashSet::new();
    walk_tree(root, |node| {
        if !node.is_named() || !spec.ident_kinds.contains(&node.kind()) {
            return;
        }
        let start = node.start_byte();
        if def_names.contains(&start) {
            return;
        }
        let Ok(name) = node.utf8_text(source) else {
            return;
        };
        if name.len() < MIN_REF_LEN || spec.ignore_names.contains(&name) {
            return;
        }
        let position = node.start_position();
        let line = position.row + 1;
        let column = position.column + 1;
        if !seen.insert((name.to_string(), line, column)) {
            return;
        }
        let kind = if calls.contains(&start) {
            RefKind::Call
        } else if spec.type_kinds.contains(&node.kind()) {
            RefKind::Type
        } else {
            RefKind::Name
        };
        refs.push(Ref {
            name: name.to_string(),
            line,
            column,
            kind,
        });
    });
    refs
}
