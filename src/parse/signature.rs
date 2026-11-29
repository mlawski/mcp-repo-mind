//! One-line signatures for definitions.

/// Longest signature kept, in characters.
pub const MAX_SIGNATURE_CHARS: usize = 240;

/// Collapses a definition header (source text before its body) into one line.
pub fn signature(header: &str) -> String {
    let collapsed = header.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_end_matches(['{', ':', ' ']);
    truncate(trimmed, MAX_SIGNATURE_CHARS)
}

/// Cuts `text` to at most `max` characters, ending with `…` when shortened.
pub fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}
