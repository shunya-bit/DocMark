//! Minimal JSON-RPC 2.0 transport with LSP `Content-Length` framing.
//!
//! Reads and writes one framed message at a time without requiring an async
//! runtime. Header names are matched case-insensitively and both `\r\n` and
//! `\n` line endings are accepted.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{self, BufRead, Write};

/// Incoming JSON-RPC 2.0 message (either a request or a notification).
#[derive(Debug, Clone, Deserialize)]
pub struct Request {
    /// Protocol version string (expected to be `"2.0"`).
    pub jsonrpc: Option<String>,
    /// Request identifier. Absent (`None`) for notifications.
    pub id: Option<Value>,
    /// Method name dispatched by [`crate::Server`].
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

/// Read one `Content-Length`-framed JSON-RPC message from `reader`.
///
/// Returns `Ok(None)` when EOF is reached before the next header block.
/// Returns `io::ErrorKind::InvalidData` if the `Content-Length` header is
/// missing, invalid, or if the message body is not valid JSON.
pub fn read_message<R: BufRead>(reader: &mut R) -> io::Result<Option<Request>> {
    let mut content_length: Option<usize> = None;
    let mut header = String::new();

    loop {
        header.clear();
        let bytes_read = reader.read_line(&mut header)?;
        if bytes_read == 0 {
            return Ok(None);
        }

        let trimmed = header.trim_end_matches(&['\r', '\n'][..]);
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

    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;

    let req = serde_json::from_slice::<Request>(&body)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(Some(req))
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
}
