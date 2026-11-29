use mcp_repo_mind::mcp::transport::{Frame, LineReader, write_message};
use serde_json::json;
use tokio::io::BufReader;

async fn frames(input: &'static [u8], limit: usize) -> Vec<Frame> {
    let mut reader = LineReader::with_limit(BufReader::with_capacity(3, input), limit);
    let mut out = Vec::new();
    loop {
        let frame = reader.next_frame().await.unwrap();
        let done = frame == Frame::Eof;
        out.push(frame);
        if done {
            return out;
        }
    }
}

fn line(text: &str) -> Frame {
    Frame::Line(text.to_string())
}

#[tokio::test]
async fn splits_lines_across_small_buffers() {
    let got = frames(b"{\"a\":1}\r\n\n{\"b\":2}\n", 1024).await;
    assert_eq!(
        got,
        vec![line("{\"a\":1}"), line(""), line("{\"b\":2}"), Frame::Eof]
    );
}

#[tokio::test]
async fn returns_last_line_without_newline() {
    let got = frames(b"first\nlast", 1024).await;
    assert_eq!(got, vec![line("first"), line("last"), Frame::Eof]);
}

#[tokio::test]
async fn drains_oversized_lines_and_recovers() {
    let got = frames(b"abcdefghij\nok\nxxxxxxxx", 4).await;
    assert_eq!(
        got,
        vec![Frame::TooLarge, line("ok"), Frame::TooLarge, Frame::Eof]
    );
}

#[tokio::test]
async fn reports_invalid_utf8_and_recovers() {
    let got = frames(b"\xff\xfe\nok\n", 1024).await;
    assert_eq!(got, vec![Frame::InvalidUtf8, line("ok"), Frame::Eof]);
}

#[tokio::test]
async fn empty_input_is_eof() {
    assert_eq!(frames(b"", 1024).await, vec![Frame::Eof]);
}

#[tokio::test]
async fn writes_one_escaped_line_per_message() {
    let mut out: Vec<u8> = Vec::new();
    write_message(&mut out, &json!({"text": "a\nb"}))
        .await
        .unwrap();
    write_message(&mut out, &json!(1)).await.unwrap();
    assert_eq!(out, b"{\"text\":\"a\\nb\"}\n1\n");
}
