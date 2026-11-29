//! Builds safe FTS5 `MATCH` expressions from free text.

/// Distinct words of a query that are searched; later words are ignored.
pub const MAX_QUERY_WORDS: usize = 16;

/// Turns free text into an FTS5 expression that matches any of its words as a
/// prefix: `cache bug` becomes `"cache"* OR "bug"*`.
///
/// Every word is a quoted string, so FTS5 syntax in the input (`AND`, `NEAR`,
/// `title:`, `-`, parentheses, quotes) is plain text. Words without a letter
/// or digit are dropped; `None` means nothing searchable is left.
pub fn match_expression(text: &str) -> Option<String> {
    let mut terms: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        if !word.chars().any(char::is_alphanumeric) {
            continue;
        }
        let term = format!("\"{}\"*", word.replace('"', "\"\""));
        if terms.contains(&term) {
            continue;
        }
        terms.push(term);
        if terms.len() == MAX_QUERY_WORDS {
            break;
        }
    }
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" OR "))
    }
}
