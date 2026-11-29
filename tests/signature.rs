use mcp_repo_mind::parse::signature::{MAX_SIGNATURE_CHARS, signature, truncate};

#[test]
fn collapses_whitespace_and_trailing_syntax() {
    assert_eq!(
        signature("pub fn new(\n    port: u16,\n) -> Self {"),
        "pub fn new( port: u16, ) -> Self"
    );
    assert_eq!(signature("def run(self) -> int:"), "def run(self) -> int");
    assert_eq!(signature("class Child(Base):\n"), "class Child(Base)");
    assert_eq!(signature("  type Id = string;  "), "type Id = string;");
}

#[test]
fn truncates_long_headers_on_char_boundaries() {
    let long = format!("fn f({})", "ä".repeat(400));
    let result = signature(&long);
    assert_eq!(result.chars().count(), MAX_SIGNATURE_CHARS);
    assert!(result.ends_with('…'));
    assert_eq!(truncate("short", 10), "short");
    assert_eq!(truncate("abcdef", 4), "abc…");
}
