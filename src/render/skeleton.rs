//! File skeleton: signatures with line numbers; bodies collapsed.

use super::text::{line_label, span_lines};
use crate::lang::Lang;
use crate::lang::spec::spec;
use crate::parse::{Def, ParsedFile};

/// Data definitions spanning at most this many lines are shown verbatim.
pub const VERBATIM_DATA_LINES: usize = 15;

/// Renders `parsed` (parsed from `source`) as an indented outline.
pub fn render_skeleton(rel: &str, lang: Lang, source: &str, parsed: &ParsedFile) -> String {
    let mut out = format!("{rel} ({}, {} lines", lang.name(), parsed.line_count);
    if parsed.has_errors {
        out.push_str(", has syntax errors");
    }
    out.push_str(")\n");
    if parsed.defs.is_empty() {
        out.push_str("(no definitions)\n");
        return out;
    }

    let mut children: Vec<Vec<usize>> = vec![Vec::new(); parsed.defs.len()];
    let mut roots = Vec::new();
    for (index, def) in parsed.defs.iter().enumerate() {
        match def.parent {
            Some(parent) => children[parent].push(index),
            None => roots.push(index),
        }
    }
    let skeleton = Skeleton {
        lang,
        source,
        defs: &parsed.defs,
        children: &children,
    };
    for root in roots {
        skeleton.render(&mut out, root);
    }
    out
}

struct Skeleton<'a> {
    lang: Lang,
    source: &'a str,
    defs: &'a [Def],
    children: &'a [Vec<usize>],
}

impl Skeleton<'_> {
    fn render(&self, out: &mut String, index: usize) {
        let def = &self.defs[index];
        let indent = "  ".repeat(def.depth);
        let label = line_label(&def.span);
        if is_verbatim(def) {
            push_verbatim(out, &indent, &label, span_lines(self.source, &def.span));
            return;
        }
        let children = &self.children[index];
        let marker = if children.is_empty() {
            self.collapse_marker(def)
        } else {
            ""
        };
        out.push_str(&format!("{indent}{label}: {}{marker}\n", def.signature));
        for &child in children {
            self.render(out, child);
        }
    }

    fn collapse_marker(&self, def: &Def) -> &'static str {
        let Some(body) = def.body else {
            return "";
        };
        if self.source.as_bytes().get(body.start_byte) == Some(&b'{') {
            " { ... }"
        } else if spec(self.lang).indent_bodies {
            ": ..."
        } else {
            " ..."
        }
    }
}

fn is_verbatim(def: &Def) -> bool {
    def.kind.is_data() && def.span.end_line - def.span.start_line < VERBATIM_DATA_LINES
}

/// Writes `text` with `label` on its first line, re-indented to `indent`.
fn push_verbatim(out: &mut String, indent: &str, label: &str, text: &str) {
    let mut lines = text.lines();
    let first = lines.next().unwrap_or("");
    let body = first.trim_start();
    let base = &first[..first.len() - body.len()];
    out.push_str(&format!("{indent}{label}: {}\n", body.trim_end()));
    for line in lines {
        let line = line.strip_prefix(base).unwrap_or(line).trim_end();
        out.push_str(&format!("{indent}{line}\n"));
    }
}
