//! Fuzzy matching of symbol names: exact > prefix > substring > subsequence.

const EXACT: u32 = 10_000;
const EXACT_IGNORING_CASE: u32 = 9_000;
const PREFIX: u32 = 8_000;
const SUBSTRING: u32 = 6_000;
const SUBSTRING_AT_BOUNDARY: u32 = 500;
const SUBSEQUENCE: u32 = 1_000;
const BOUNDARY_HIT: usize = 100;

/// Scores `candidate` against `query` (higher is better); `None` if it does not match.
pub fn fuzzy_score(query: &str, candidate: &str) -> Option<u32> {
    let query = query.trim();
    if query.is_empty() {
        return None;
    }
    if candidate == query {
        return Some(EXACT);
    }
    let wanted: Vec<char> = query.chars().map(|c| c.to_ascii_lowercase()).collect();
    let original: Vec<char> = candidate.chars().collect();
    let lower: Vec<char> = original.iter().map(|c| c.to_ascii_lowercase()).collect();
    let extra = lower.len().saturating_sub(wanted.len());

    if lower == wanted {
        return Some(EXACT_IGNORING_CASE);
    }
    if lower.starts_with(&wanted) {
        return Some(PREFIX - capped(extra, 999));
    }
    if let Some(pos) = lower
        .windows(wanted.len())
        .position(|w| w == wanted.as_slice())
    {
        let bonus = if is_boundary(&original, pos) {
            SUBSTRING_AT_BOUNDARY
        } else {
            0
        };
        return Some(SUBSTRING + bonus - capped(pos, 99) - capped(extra, 399));
    }
    let positions = subsequence(&original, &lower, &wanted, true)
        .or_else(|| subsequence(&original, &lower, &wanted, false))?;
    let hits = positions
        .iter()
        .filter(|&&pos| is_boundary(&original, pos))
        .count();
    let last = positions.last().copied().unwrap_or(0);
    let skipped = last + 1 - wanted.len();
    Some(SUBSEQUENCE + capped(hits * BOUNDARY_HIT, 2_000) - capped(skipped, 999))
}

fn capped(value: usize, max: u32) -> u32 {
    u32::try_from(value).map_or(max, |v| v.min(max))
}

/// Start of a word: index 0, after a separator, or a lower→upper camelCase step.
fn is_boundary(chars: &[char], pos: usize) -> bool {
    if pos == 0 {
        return true;
    }
    let (prev, current) = (chars[pos - 1], chars[pos]);
    matches!(prev, '_' | '-' | '.' | ':' | ' ') || (prev.is_lowercase() && current.is_uppercase())
}

/// Positions of `wanted` in `lower` as a subsequence. With `prefer_boundaries`, each
/// character jumps to the next word boundary that matches, if there is one.
fn subsequence(
    original: &[char],
    lower: &[char],
    wanted: &[char],
    prefer_boundaries: bool,
) -> Option<Vec<usize>> {
    let mut positions = Vec::with_capacity(wanted.len());
    let mut from = 0;
    for &c in wanted {
        let rest = from..lower.len();
        let boundary = prefer_boundaries
            .then(|| {
                rest.clone()
                    .find(|&i| lower[i] == c && is_boundary(original, i))
            })
            .flatten();
        let pos = boundary.or_else(|| rest.clone().find(|&i| lower[i] == c))?;
        positions.push(pos);
        from = pos + 1;
    }
    Some(positions)
}
