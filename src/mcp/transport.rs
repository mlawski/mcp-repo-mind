//! Newline-delimited message framing for the MCP stdio transport.

use std::io;

use serde_json::Value;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};

/// Largest accepted message (one line), in bytes.
pub const MAX_MESSAGE_BYTES: usize = 8 * 1024 * 1024;

/// One unit read from the input stream.
#[derive(Debug, PartialEq, Eq)]
pub enum Frame {
    /// A complete line without its `\n` / `\r\n` terminator.
    Line(String),
    /// The line exceeded the size limit and was discarded.
    TooLarge,
    /// The line was not valid UTF-8 and was discarded.
    InvalidUtf8,
    /// The input stream is closed.
    Eof,
}

/// Reads lines with a hard size limit (unlike `read_line`).
pub struct LineReader<R> {
    inner: R,
    buf: Vec<u8>,
    max: usize,
}

impl<R: AsyncBufRead + Unpin> LineReader<R> {
    pub fn new(inner: R) -> Self {
        Self::with_limit(inner, MAX_MESSAGE_BYTES)
    }

    pub fn with_limit(inner: R, max: usize) -> Self {
        LineReader {
            inner,
            buf: Vec::new(),
            max,
        }
    }

    /// Reads the next frame. A final line without `\n` is still returned.
    pub async fn next_frame(&mut self) -> io::Result<Frame> {
        self.buf.clear();
        let mut too_large = false;
        loop {
            let available = self.inner.fill_buf().await?;
            if available.is_empty() {
                if too_large {
                    return Ok(Frame::TooLarge);
                }
                if self.buf.is_empty() {
                    return Ok(Frame::Eof);
                }
                break;
            }
            let newline = available.iter().position(|&byte| byte == b'\n');
            let content_len = newline.unwrap_or(available.len());
            if !too_large {
                if self.buf.len() + content_len > self.max {
                    too_large = true;
                    self.buf = Vec::new();
                } else {
                    self.buf.extend_from_slice(&available[..content_len]);
                }
            }
            let consumed = newline.map_or(available.len(), |index| index + 1);
            self.inner.consume(consumed);
            if newline.is_some() {
                break;
            }
        }
        if too_large {
            return Ok(Frame::TooLarge);
        }
        if self.buf.last() == Some(&b'\r') {
            self.buf.pop();
        }
        match String::from_utf8(std::mem::take(&mut self.buf)) {
            Ok(line) => Ok(Frame::Line(line)),
            Err(_) => Ok(Frame::InvalidUtf8),
        }
    }
}

/// Writes one message as a single line and flushes.
pub async fn write_message<W: AsyncWrite + Unpin>(
    writer: &mut W,
    message: &Value,
) -> io::Result<()> {
    let mut bytes = serde_json::to_vec(message).map_err(io::Error::other)?;
    bytes.push(b'\n');
    writer.write_all(&bytes).await?;
    writer.flush().await
}
