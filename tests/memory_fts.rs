use mcp_repo_mind::memory::fts::{MAX_QUERY_WORDS, match_expression};
use mcp_repo_mind::memory::schema::{configure, migrate};
use rusqlite::Connection;

fn database() -> Connection {
    let mut conn = Connection::open_in_memory().unwrap();
    configure(&conn).unwrap();
    migrate(&mut conn).unwrap();
    conn.execute(
        "INSERT INTO learnings (kind, title, body, module, symbol, tags, created_at, updated_at)
         VALUES ('bug', 'Parse args cached', 'Über NEAR \"quotes\"', 'src/tools/args.rs', 'parse_args', 'cli', 'now', 'now')",
        [],
    )
    .unwrap();
    conn
}

fn hits(conn: &Connection, text: &str) -> i64 {
    let expression = match_expression(text).expect("searchable");
    conn.query_row(
        "SELECT count(*) FROM learnings_fts WHERE learnings_fts MATCH ?1",
        [expression],
        |row| row.get(0),
    )
    .unwrap_or_else(|e| panic!("{text:?} failed: {e}"))
}

#[test]
fn words_become_quoted_prefix_terms() {
    assert_eq!(
        match_expression("cache  bug").as_deref(),
        Some("\"cache\"* OR \"bug\"*")
    );
    assert_eq!(
        match_expression("say \"hi\"").as_deref(),
        Some("\"say\"* OR \"\"\"hi\"\"\"*")
    );
}

#[test]
fn unsearchable_input_gives_none() {
    assert_eq!(match_expression(""), None);
    assert_eq!(match_expression("  -- *** \"\" () "), None);
}

#[test]
fn duplicates_are_dropped_and_words_capped() {
    assert_eq!(
        match_expression("a a b").as_deref(),
        Some("\"a\"* OR \"b\"*")
    );
    let text: Vec<String> = (0..40).map(|i| format!("w{i}")).collect();
    let expression = match_expression(&text.join(" ")).unwrap();
    assert_eq!(expression.matches(" OR ").count(), MAX_QUERY_WORDS - 1);
}

#[test]
fn expressions_are_valid_fts5() {
    let conn = database();
    let hostile = [
        "title:parse",
        "NEAR(a b)",
        "a AND OR NOT b",
        "\"unterminated",
        "-flag",
        "^start",
        "parse_args(x)",
        "x* y\"z",
        "{module}",
        "'single'",
    ];
    for text in hostile {
        hits(&conn, text);
    }
    assert_eq!(hits(&conn, "cache"), 1, "prefix matches 'cached'");
    assert_eq!(hits(&conn, "parse_args"), 1);
    assert_eq!(hits(&conn, "uber"), 1);
    assert_eq!(hits(&conn, "near"), 1, "NEAR is a plain word");
    assert_eq!(hits(&conn, "zebra"), 0);
}
