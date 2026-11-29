use mcp_repo_mind::parse::Span;
use mcp_repo_mind::render::{estimate_tokens, line_label, span_lines};

fn span(start_byte: usize, end_byte: usize, start_line: usize, end_line: usize) -> Span {
    Span {
        start_byte,
        end_byte,
        start_line,
        end_line,
    }
}

#[test]
fn estimates_round_up() {
    assert_eq!(estimate_tokens(""), 0);
    assert_eq!(estimate_tokens("a"), 1);
    assert_eq!(estimate_tokens("abcd"), 1);
    assert_eq!(estimate_tokens("abcde"), 2);
    assert_eq!(estimate_tokens("ééééé"), 2, "counts chars, not bytes");
}

#[test]
fn labels_single_lines_and_ranges() {
    assert_eq!(line_label(&span(0, 1, 3, 3)), "L3");
    assert_eq!(line_label(&span(0, 1, 3, 9)), "L3-9");
}

#[test]
fn slices_whole_lines() {
    let source = "mod a {\n    pub struct S {\n        x: u8,\n    }\n}\n";
    let start = source.find("struct").unwrap();
    let end = source.find("    }\n").unwrap() + 5;
    assert_eq!(
        span_lines(source, &span(start, end, 2, 4)),
        "    pub struct S {\n        x: u8,\n    }"
    );
    let through_newline = end + 1;
    assert_eq!(
        span_lines(source, &span(start, through_newline, 2, 4)),
        "    pub struct S {\n        x: u8,\n    }"
    );
    assert_eq!(span_lines("no newline", &span(3, 10, 1, 1)), "no newline");
    assert_eq!(span_lines("abc", &span(50, 60, 9, 9)), "");
}
