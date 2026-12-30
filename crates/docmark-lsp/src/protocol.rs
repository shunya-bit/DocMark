//! Minimal JSON-RPC 2.0 transport with LSP `Content-Length` framing.
//!
//! Reads and writes one framed message at a time without requiring an async
//! runtime. Header names are matched case-insensitively and both `\r\n` and
//! `\n` line endings are accepted.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, BufRead, Read, Write};

/// Incoming JSON-RPC 2.0 message (either a request or a notification).
#[derive(Debug, Clone, Deserialize)]
pub struct Request {
    /// Protocol version string (expected to be `"2.0"`).
    pub jsonrpc: Option<String>,
    /// Request identifier. Absent (`None`) for notifications.
    pub id: Option<Value>,
    /// Method name dispatched by [`crate::Server`]. Empty for responses.
    #[serde(default)]
    pub method: String,
    /// Optional parameters payload. Defaults to `Value::Null`.
    #[serde(default)]
    pub params: Value,
}

/// Outgoing JSON-RPC 2.0 response sent in reply to a request.
#[derive(Debug, Clone, Serialize)]
pub struct Response {
    /// Protocol version string (`"2.0"`).
    pub jsonrpc: &'static str,
    /// Identifier copied from the originating [`Request`].
    pub id: Value,
    /// Result value on success. Omitted when an error is returned.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    /// Error object on failure. Omitted when a result is returned.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<ResponseError>,
}

/// Error details attached to a failed [`Response`].
#[derive(Debug, Clone, Serialize)]
pub struct ResponseError {
    /// Standard JSON-RPC error code (for example, `-32601` for method not found).
    pub code: i32,
    /// Human-readable description of the error.
    pub message: String,
}

/// Outgoing JSON-RPC 2.0 notification (no `id` field).
#[derive(Debug, Clone, Serialize)]
pub struct Notification {
    /// Protocol version string (`"2.0"`).
    pub jsonrpc: &'static str,
    /// Notification method name (for example, `"textDocument/publishDiagnostics"`).
    pub method: &'static str,
    /// Notification payload.
    pub params: Value,
}

impl Response {
    /// Construct a successful response for `id` with `result`.
    pub fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: Some(result),
            error: None,
        }
    }

    /// Construct an error response for `id` with JSON-RPC `code` and `message`.
    pub fn err(id: Value, code: i32, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(ResponseError {
                code,
                message: message.into(),
            }),
        }
    }
}

/// Maximum allowed LSP message body size (8 MiB).
pub const MAX_MESSAGE_BYTES: usize = 8 * 1024 * 1024;
/// Maximum allowed length for a single LSP header line (8 KiB).
pub const MAX_HEADER_LINE_BYTES: usize = 8 * 1024;
/// Maximum allowed aggregate size for all headers of one LSP message (64 KiB).
pub const MAX_HEADER_TOTAL_BYTES: usize = 64 * 1024;
/// Hard ceiling for draining an oversized message body without disconnecting (64 MiB).
pub const MAX_DISCARD_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    buf: &mut Vec<u8>,
    max_bytes: usize,
) -> io::Result<usize> {
    buf.clear();
    let limit = (max_bytes as u64).saturating_add(1);
    let read = reader.by_ref().take(limit).read_until(b'\n', buf)?;
    if read > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "LSP header line exceeds maximum allowed size",
        ));
    }
    Ok(read)
}

pub(crate) enum IncomingMessage {
    Request(Request),
    ParseError(String),
    Oversized,
    Eof,
}

fn read_content_length<R: BufRead>(reader: &mut R) -> io::Result<Option<usize>> {
    let mut content_length: Option<usize> = None;
    let mut total_header_bytes: usize = 0;
    let mut raw_line = Vec::new();

    loop {
        let bytes_read = read_bounded_line(reader, &mut raw_line, MAX_HEADER_LINE_BYTES)?;
        if bytes_read == 0 {
            return Ok(None);
        }

        total_header_bytes = total_header_bytes.saturating_add(bytes_read);
        if total_header_bytes > MAX_HEADER_TOTAL_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "LSP headers exceed maximum allowed size",
            ));
        }

        let header = std::str::from_utf8(&raw_line)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid UTF-8 in header"))?;
        let trimmed = header.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }

        if let Some((name, value)) = trimmed.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                let len = value.trim().parse::<usize>().map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidData, "invalid Content-Length header")
                })?;
                content_length = Some(len);
            }
        }
    }

    let len = content_length.ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "missing Content-Length header")
    })?;
    Ok(Some(len))
}

/// Read one `Content-Length`-framed JSON-RPC message from `reader`.
///
/// Returns `Ok(None)` when EOF is reached before the next header block.
/// Returns `io::ErrorKind::InvalidData` if the headers are missing, invalid,
/// oversized, or if the message body is oversized or not valid JSON.
pub fn read_message<R: BufRead>(reader: &mut R) -> io::Result<Option<Request>> {
    let Some(len) = read_content_length(reader)? else {
        return Ok(None);
    };
    if len > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Content-Length exceeds maximum allowed message size",
        ));
    }

    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;

    let req = serde_json::from_slice::<Request>(&body)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(Some(req))
}

pub(crate) fn read_message_or_skip<R: BufRead>(reader: &mut R) -> io::Result<IncomingMessage> {
    let Some(len) = read_content_length(reader)? else {
        return Ok(IncomingMessage::Eof);
    };
    if len > MAX_DISCARD_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Content-Length exceeds maximum discardable message size",
        ));
    }
    if len > MAX_MESSAGE_BYTES {
        let skipped = io::copy(&mut reader.by_ref().take(len as u64), &mut io::sink())?;
        if skipped != len as u64 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "EOF while skipping oversized LSP message",
            ));
        }
        return Ok(IncomingMessage::Oversized);
    }

    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;

    match serde_json::from_slice::<Request>(&body) {
        Ok(req) => Ok(IncomingMessage::Request(req)),
        Err(e) => Ok(IncomingMessage::ParseError(format!("parse error: {e}"))),
    }
}

/// Serialize `msg` as JSON and write it to `writer` with `Content-Length` framing.
pub fn write_message<W: Write, T: Serialize>(writer: &mut W, msg: &T) -> io::Result<()> {
    let bytes =
        serde_json::to_vec(msg).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    write!(writer, "Content-Length: {}\r\n\r\n", bytes.len())?;
    writer.write_all(&bytes)?;
    writer.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn round_trips_framed_message() {
        let payload = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        });
        let mut buf = Vec::new();
        write_message(&mut buf, &payload).expect("write failed");

        let mut cursor = io::Cursor::new(buf);
        let parsed = read_message(&mut cursor)
            .expect("read failed")
            .expect("expected message");
        assert_eq!(parsed.id, Some(json!(1)));
        assert_eq!(parsed.method, "initialize");
        assert!(read_message(&mut cursor)
            .expect("eof read failed")
            .is_none());
    }

    #[test]
    fn accepts_lowercase_header_and_lf_terminator() {
        let body = r#"{"jsonrpc":"2.0","method":"initialized"}"#;
        let raw = format!("content-length: {}\n\n{body}", body.len());
        let mut cursor = io::Cursor::new(raw.into_bytes());
        let parsed = read_message(&mut cursor)
            .expect("read failed")
            .expect("expected message");
        assert_eq!(parsed.method, "initialized");
        assert!(parsed.id.is_none());
    }

    #[test]
    fn rejects_missing_content_length() {
        let raw = b"Content-Type: application/vscode-jsonrpc\r\n\r\n{}";
        let mut cursor = io::Cursor::new(&raw[..]);
        let err = read_message(&mut cursor).expect_err("expected error");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn rejects_non_numeric_content_length() {
        let raw = b"Content-Length: abc\r\n\r\n{}";
        let mut cursor = io::Cursor::new(&raw[..]);
        let err = read_message(&mut cursor).expect_err("expected error");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn rejects_missing_content_length_without_allocating() {
        let raw = b"Content-Length: 99999999999999\r\n\r\n{}";
        let mut cursor = io::Cursor::new(&raw[..]);
        let err = read_message(&mut cursor).expect_err("expected error");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn rejects_oversized_header_line() {
        let mut raw = vec![b'A'; MAX_HEADER_LINE_BYTES + 16];
        raw.extend_from_slice(b"\r\n\r\n{}");
        let mut cursor = io::Cursor::new(raw);
        let err = read_message(&mut cursor).expect_err("expected error");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn rejects_oversized_total_headers() {
        let line = format!("X-Pad: {}\r\n", "a".repeat(2048));
        let mut raw = String::new();
        while raw.len() <= MAX_HEADER_TOTAL_BYTES {
            raw.push_str(&line);
        }
        raw.push_str("Content-Length: 2\r\n\r\n{}");
        let mut cursor = io::Cursor::new(raw.into_bytes());
        let err = read_message(&mut cursor).expect_err("expected error");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn accepts_message_without_method_field() {
        let body = r#"{"jsonrpc":"2.0","id":7,"result":null}"#;
        let raw = format!("Content-Length: {}\r\n\r\n{body}", body.len());
        let mut cursor = io::Cursor::new(raw.into_bytes());
        let parsed = read_message(&mut cursor)
            .expect("read failed")
            .expect("expected message");
        assert_eq!(parsed.method, "");
    }

    #[test]
    fn skips_oversized_body_within_discard_cap() {
        let big_len = MAX_MESSAGE_BYTES + 16;
        let follow = r#"{"jsonrpc":"2.0","method":"exit"}"#;
        let mut raw = format!("Content-Length: {big_len}\r\n\r\n").into_bytes();
        raw.extend(vec![b' '; big_len]);
        raw.extend_from_slice(
            format!("Content-Length: {}\r\n\r\n{follow}", follow.len()).as_bytes(),
        );
        let mut cursor = io::Cursor::new(raw);
        assert!(matches!(
            read_message_or_skip(&mut cursor).unwrap(),
            IncomingMessage::Oversized
        ));
        assert!(matches!(
            read_message_or_skip(&mut cursor).unwrap(),
            IncomingMessage::Request(r) if r.method == "exit"
        ));
    }
}
