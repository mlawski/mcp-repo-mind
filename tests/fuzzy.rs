use mcp_repo_mind::tools::fuzzy::fuzzy_score;

fn score(query: &str, candidate: &str) -> u32 {
    fuzzy_score(query, candidate).unwrap_or_else(|| panic!("'{query}' should match '{candidate}'"))
}

#[test]
fn tiers_are_ordered() {
    let ranked = [
        "parse",
        "Parse",
        "parse_config",
        "my_parse",
        "reparse",
        "p_a_r_s_e",
    ];
    let scores: Vec<u32> = ranked.iter().map(|c| score("parse", c)).collect();
    assert!(scores.windows(2).all(|w| w[0] > w[1]), "{scores:?}");
    assert_eq!(scores[0], 10_000);
    assert_eq!(scores[1], 9_000);
    assert_eq!(scores[2], 8_000 - 7);
    assert_eq!(fuzzy_score("parse", "xyz"), None);
}

#[test]
fn tighter_matches_win_inside_a_tier() {
    assert!(score("parse", "parse_x") > score("parse", "parse_config_file"));
    assert!(score("cfg", "get_cfg") > score("cfg", "get_long_cfg"));
}

#[test]
fn word_boundaries_are_preferred() {
    assert!(score("gc", "getConfig") > score("gc", "logic"));
    assert!(score("pc", "parse_config") > score("pc", "epic"));
    assert_eq!(fuzzy_score("ab", "xa_b_a").map(|s| s > 0), Some(true));
}

#[test]
fn tiers_never_overlap() {
    let worst_prefix = score("a", &format!("a{}", "x".repeat(5_000)));
    let best_substring = score("b", "_b");
    assert!(
        worst_prefix > best_substring,
        "{worst_prefix} vs {best_substring}"
    );

    let worst_substring = score("b", &format!("{}b", "x".repeat(5_000)));
    let query: String = ('a'..='y').collect();
    let spread: Vec<String> = query.chars().map(String::from).collect();
    let best_subsequence = score(&query, &spread.join("_"));
    assert!(
        worst_substring > best_subsequence,
        "{worst_substring} vs {best_subsequence}"
    );
    assert!(best_subsequence > 0);
}

#[test]
fn case_insensitive_unicode_safe_and_empty_queries() {
    assert_eq!(
        score("PARSE", "parse_config"),
        score("parse", "parse_config")
    );
    assert!(fuzzy_score("żó", "zażółć").is_some());
    assert!(fuzzy_score("łć", "zażółć_gęślą").is_some());
    assert!(fuzzy_score("zgl", "zażółć_gęślą").is_some());
    assert_eq!(fuzzy_score("", "anything"), None);
    assert_eq!(fuzzy_score("   ", "anything"), None);
}
