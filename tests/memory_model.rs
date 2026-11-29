use mcp_repo_mind::memory::model::{MAX_TAG_CHARS, MAX_TAGS, MAX_TITLE_CHARS};
use mcp_repo_mind::memory::{
    Kind, Learning, LearningPatch, NO_REASON, clean_body, clean_reason, clean_symbol, clean_tags,
    clean_title,
};

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

fn sample() -> Learning {
    Learning {
        id: 7,
        kind: Kind::Decision,
        title: "Old title".to_string(),
        body: "Old body".to_string(),
        module: Some("src/a.rs".to_string()),
        symbol: Some("A::b".to_string()),
        tags: strings(&["x"]),
        created_at: "2024-05-01T12:00:00Z".to_string(),
        updated_at: "2024-05-01T12:00:00Z".to_string(),
        invalidated_at: None,
        invalid_reason: None,
    }
}

#[test]
fn kind_names_round_trip() {
    for kind in Kind::ALL {
        assert_eq!(Kind::parse(kind.as_str()), Some(kind));
    }
    assert_eq!(Kind::parse("Decision"), None);
    let kind: Kind = serde_json::from_str("\"gotcha\"").unwrap();
    assert_eq!(kind, Kind::Gotcha);
}

#[test]
fn titles_are_one_bounded_line() {
    assert_eq!(
        clean_title("  Fix\n the   cache ").unwrap(),
        "Fix the cache"
    );
    let error = clean_title(" \n ").unwrap_err().to_string();
    assert_eq!(error, "title must not be empty");

    let longest = "é".repeat(MAX_TITLE_CHARS);
    assert_eq!(clean_title(&longest).unwrap(), longest);
    let error = clean_title(&format!("{longest}é")).unwrap_err().to_string();
    assert_eq!(error, "title has 201 characters; the limit is 200");
}

#[test]
fn bodies_keep_lines_but_normalize_endings() {
    assert_eq!(clean_body("  a\r\n\r\nb\n ").unwrap(), "a\n\nb");
    assert!(clean_body("\r\n").is_err());
}

#[test]
fn blank_symbols_and_reasons_have_defaults() {
    assert_eq!(clean_symbol("  ").unwrap(), None);
    assert_eq!(
        clean_symbol(" Git::run ").unwrap(),
        Some("Git::run".to_string())
    );
    assert_eq!(clean_reason(None).unwrap(), NO_REASON);
    assert_eq!(clean_reason(Some(" ")).unwrap(), NO_REASON);
    assert_eq!(
        clean_reason(Some("replaced\nby #4")).unwrap(),
        "replaced by #4"
    );
}

#[test]
fn tags_are_split_lowercased_and_deduplicated() {
    let tags = clean_tags(&strings(&["#Cache", "perf, CACHE", " ", "db sql", "c#"])).unwrap();
    assert_eq!(tags, ["cache", "perf", "db", "sql", "c#"]);

    let many: Vec<String> = (0..=MAX_TAGS).map(|i| format!("t{i}")).collect();
    let error = clean_tags(&many).unwrap_err().to_string();
    assert_eq!(error, "at most 10 tags are allowed, got 11");

    let long = "x".repeat(MAX_TAG_CHARS + 1);
    assert!(
        clean_tags(&[long])
            .unwrap_err()
            .to_string()
            .contains("longer than 32")
    );
    assert!(clean_tags(&strings(&["a\u{7}b"])).is_err());
}

#[test]
fn patches_keep_clear_or_replace_fields() {
    assert!(LearningPatch::default().is_empty());

    let patch = LearningPatch {
        body: Some("New body".to_string()),
        module: Some(None),
        ..LearningPatch::default()
    };
    assert!(!patch.is_empty());
    let next = patch.apply(&sample());
    assert_eq!(next.kind, Kind::Decision);
    assert_eq!(next.title, "Old title");
    assert_eq!(next.body, "New body");
    assert_eq!(next.module, None);
    assert_eq!(next.symbol, Some("A::b".to_string()));
    assert_eq!(next.tags, ["x"]);
}
