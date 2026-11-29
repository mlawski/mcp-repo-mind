//! Parses one source file into definitions and references.

use std::collections::HashSet;
use std::path::Path;

use tree_sitter::{Node, Parser, QueryCursor, StreamingIterator};

use super::model::{ParsedFile, Span, SymbolKind};
use super::nest::{RawDef, nest};
use super::refs::{collect_refs, walk_tree};
use super::signature::signature;
use crate::error::{AppError, Result};
use crate::lang::Lang;
use crate::lang::grammar;
use crate::lang::query::{Role, tag_query};
use crate::lang::spec::spec;

/// Parses `source` as `lang`. Syntax errors are tolerated (`has_errors`).
pub fn parse_source(lang: Lang, source: &str) -> Result<ParsedFile> {
    let tags = tag_query(lang)?;
    let settings = spec(lang);
    let mut parser = Parser::new();
    parser
        .set_language(&grammar::language(lang))
        .map_err(|e| AppError::Parse(format!("{}: {e}", lang.name())))?;
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| AppError::Parse(format!("{}: parser returned no tree", lang.name())))?;
    let root = tree.root_node();
    let bytes = source.as_bytes();

    let mut raw = Vec::new();
    let mut def_names = HashSet::new();
    let mut calls = HashSet::new();
    let mut cursor = QueryCursor::new();
    let mut matches = cursor.matches(&tags.query, root, bytes);
    while let Some(m) = matches.next() {
        let mut def: Option<(SymbolKind, Node<'_>)> = None;
        let (mut name, mut body, mut scope) = (None, None, None);
        for capture in m.captures() {
            match tags.roles[capture.index as usize] {
                Role::Def(kind) => def = Some((kind, capture.node)),
                Role::Name => name = Some(capture.node),
                Role::Body => body = Some(capture.node),
                Role::Scope => scope = Some(capture.node),
                Role::Call => {
                    calls.insert(capture.node.start_byte());
                }
                Role::Ignore => {}
            }
        }
        let (Some((kind, node)), Some(name_node)) = (def, name) else {
            continue;
        };
        let Ok(name_text) = name_node.utf8_text(bytes) else {
            continue;
        };
        if kind.defines_name() {
            def_names.insert(defined_name_start(name_node, bytes, settings.scope_sep));
        }
        let scope = scope
            .and_then(|s| s.utf8_text(bytes).ok())
            .map(str::to_string);
        raw.push(raw_def(source, kind, node, name_text, body, scope));
    }

    Ok(ParsedFile {
        defs: nest(raw, settings.scope_sep),
        refs: collect_refs(root, bytes, settings, &def_names, &calls),
        line_count: source.lines().count(),
        has_errors: root.has_error(),
    })
}

/// Reads a file as UTF-8 (lossy) without a leading byte-order mark.
pub fn read_source(path: &Path) -> Result<String> {
    let bytes =
        std::fs::read(path).map_err(|e| AppError::io(format!("reading {}", path.display()), e))?;
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    };
    Ok(match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_string(),
        None => text,
    })
}

/// Reads and parses one file.
pub fn parse_file(lang: Lang, path: &Path) -> Result<ParsedFile> {
    parse_source(lang, &read_source(path)?)
}

fn raw_def(
    source: &str,
    kind: SymbolKind,
    node: Node<'_>,
    name: &str,
    body: Option<Node<'_>>,
    scope: Option<String>,
) -> RawDef {
    let span = span_of(node);
    let body = body.map(body_span);
    let start = header_start(source, span.start_byte);
    let header = match body {
        Some(b) => slice(source, start, b.start_byte.clamp(start, span.end_byte)),
        None if kind == SymbolKind::Macro => {
            let text = slice(source, start, span.end_byte);
            text.lines().next().unwrap_or("").trim_end_matches('\\')
        }
        None => slice(source, start, span.end_byte),
    };
    RawDef {
        name: name.to_string(),
        kind,
        span,
        body,
        scope,
        signature: signature(header),
    }
}

fn slice(source: &str, start: usize, end: usize) -> &str {
    source.get(start..end).unwrap_or("")
}

/// Byte and 1-based inclusive line range of a node.
fn span_of(node: Node<'_>) -> Span {
    let start = node.start_position();
    let end = node.end_position();
    let end_line = if end.column == 0 && end.row > start.row {
        end.row
    } else {
        end.row + 1
    };
    Span {
        start_byte: node.start_byte(),
        end_byte: node.end_byte(),
        start_line: start.row + 1,
        end_line,
    }
}

/// Like `span_of`, but a body made of `keyword {` tokens (Go `interface {`)
/// starts at its `{`.
fn body_span(node: Node<'_>) -> Span {
    let span = span_of(node);
    if let (Some(keyword), Some(brace)) = (node.child(0), node.child(1))
        && !keyword.is_named()
        && brace.kind() == "{"
    {
        return Span {
            start_byte: brace.start_byte(),
            start_line: brace.start_position().row + 1,
            ..span
        };
    }
    span
}

/// Line start when only keywords precede `start` on its line, else `start`.
fn header_start(source: &str, start: usize) -> usize {
    let before = slice(source, 0, start);
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    if is_words(&before[line_start..]) {
        line_start
    } else {
        start
    }
}

fn is_words(text: &str) -> bool {
    text.chars()
        .all(|c| c.is_alphanumeric() || c == '_' || c.is_whitespace())
}

/// Start byte of the identifier a name node defines: the last leaf whose text
/// is the name's final segment (`b` in `A::b`), else the node itself.
fn defined_name_start(name_node: Node<'_>, bytes: &[u8], scope_sep: &str) -> usize {
    if name_node.child_count() == 0 {
        return name_node.start_byte();
    }
    let text = name_node.utf8_text(bytes).unwrap_or_default();
    let last = text.rsplit(scope_sep).next().unwrap_or(text).trim();
    let mut found = name_node.start_byte();
    walk_tree(name_node, |node| {
        if node.child_count() == 0 && node.utf8_text(bytes).is_ok_and(|t| t == last) {
            found = node.start_byte();
        }
    });
    found
}
