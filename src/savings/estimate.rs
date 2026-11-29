//! Estimated token savings of one tool result.

use std::collections::HashSet;

use crate::index::Index;
use crate::render::estimate_tokens;
use crate::render::text::CHARS_PER_TOKEN;

/// One result compared with reading, whole, the files it covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Estimate {
    /// Indexed files the result names.
    pub files: usize,
    /// Tokens of reading those files: ceil(bytes / 4) each.
    pub baseline_tokens: usize,
    /// Tokens of the result itself: ceil(chars / 4).
    pub output_tokens: usize,
}

impl Estimate {
    /// Baseline minus output; 0 when the result is the larger of the two.
    pub fn saved_tokens(&self) -> usize {
        self.baseline_tokens.saturating_sub(self.output_tokens)
    }
}

/// Indexed files named at the start of a line of `text`, each once, in first-seen order.
pub fn covered_files<'a>(index: &Index, text: &'a str) -> Vec<&'a str> {
    let mut seen = HashSet::new();
    text.lines()
        .map(leading_path)
        .filter(|path| !path.is_empty() && index.file(path).is_some() && seen.insert(*path))
        .collect()
}

/// Estimate for a result `text` produced from `index`.
pub fn estimate_savings(index: &Index, text: &str) -> Estimate {
    let files = covered_files(index, text);
    let baseline_tokens = files
        .iter()
        .filter_map(|path| index.file(path))
        .map(|file| file_tokens(file.size))
        .sum();
    Estimate {
        files: files.len(),
        baseline_tokens,
        output_tokens: estimate_tokens(text),
    }
}

/// Text before the first `:` or ` (`; the whole line when it has neither.
fn leading_path(line: &str) -> &str {
    let end = [line.find(':'), line.find(" (")]
        .into_iter()
        .flatten()
        .min()
        .unwrap_or(line.len());
    &line[..end]
}

fn file_tokens(size: u64) -> usize {
    usize::try_from(size.div_ceil(CHARS_PER_TOKEN as u64)).unwrap_or(usize::MAX)
}
