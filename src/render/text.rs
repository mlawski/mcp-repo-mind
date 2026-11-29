//! Text helpers shared by the renderers: token estimates and line slicing.

use crate::parse::Span;

/// Approximate characters per token for source code.
pub const CHARS_PER_TOKEN: usize = 4;

/// Estimated token count of `text`: ceil(chars / 4).
pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(CHARS_PER_TOKEN)
}

/// `L12` for a single line, `L12-20` for a range.
pub fn line_label(span: &Span) -> String {
    if span.end_line > span.start_line {
        format!("L{}-{}", span.start_line, span.end_line)
    } else {
        format!("L{}", span.start_line)
    }
}

/// The complete lines covered by `span`, without the final line break.
pub fn span_lines<'s>(source: &'s str, span: &Span) -> &'s str {
    if span.start_byte > source.len() {
        return "";
    }
    let start = source
        .get(..span.start_byte)
        .and_then(|before| before.rfind('\n'))
        .map_or(0, |i| i + 1);
    let end = line_end(source, span.end_byte);
    source.get(start..end).unwrap_or("")
}

/// Byte offset of the line break that ends the line containing `end_byte - 1`.
fn line_end(source: &str, end_byte: usize) -> usize {
    let end = end_byte.min(source.len());
    if end > 0 && source.as_bytes()[end - 1] == b'\n' {
        return end - 1;
    }
    source
        .get(end..)
        .and_then(|rest| rest.find('\n'))
        .map_or(source.len(), |i| end + i)
}
