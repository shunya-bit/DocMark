#!/usr/bin/env bash
set -euo pipefail

# Applies PR 1 (fix/audit-core-lsp) for DocMark:
#   #1  O(1) checkpointed LineIndex (span.rs) & Utf16Index (position.rs)
#   #2  Evict stale document on rejected didOpen / didChange (server.rs)
#   #3  Use rfind in find_id_range so rename hits URL target (features.rs)
#   #4  Validate rename IDs against lexer rule (features.rs)
#   #10 Default Request::method, ignore "" method, drain oversized bodies up to
#       64 MiB and clear cache, and fix :::columns snippet to +++ (protocol.rs,
#       server.rs, features.rs)
# Plus regression unit tests for each fix.

if [[ ! -f "Cargo.toml" || ! -d "crates/docmark-core" || ! -d "crates/docmark-lsp" ]]; then
  echo "Error: run this script from the root of the DocMark repository." >&2
  exit 1
fi

if [[ "${SKIP_GIT:-0}" != "1" ]]; then
  current_branch="$(git rev-parse --abbrev-ref HEAD)"
  if [[ "$current_branch" != "fix/audit-core-lsp" ]]; then
    echo "==> Switching to branch fix/audit-core-lsp"
    git checkout -B fix/audit-core-lsp
  else
    echo "==> Already on branch fix/audit-core-lsp"
  fi
fi

echo "==> Patching PR 1 files with exact replacements"
python3 - << 'PYEOF'
from pathlib import Path

def replace_exact(path_str: str, old: str, new: str, label: str) -> None:
    p = Path(path_str)
    text = p.read_text(encoding="utf-8")
    count = text.count(old)
    if count != 1:
        raise SystemExit(f"ERROR [{label}] in {path_str}: expected 1 match, found {count}")
    p.write_text(text.replace(old, new, 1), encoding="utf-8")
    print(f"  ok: {path_str} ({label})")

# ---------------------------------------------------------------------------
# 1. crates/docmark-core/src/span.rs (#1)
# ---------------------------------------------------------------------------
replace_exact(
    "crates/docmark-core/src/span.rs",
    """/// Byte offset of every line start, built once per file.
pub struct LineIndex<'a> {
    source: &'a str,
    line_starts: Vec<u32>,
    /// Where line 1 really begins: after the byte-order mark, if any.
    first: usize,
}

impl<'a> LineIndex<'a> {
    /// Index `source`. Do this once per file, then ask for many positions.
    pub fn new(source: &'a str) -> Self {
        // An invisible byte-order mark (3 bytes) is not part of line 1.
        // The lexer skips it too, so positions agree with what editors show.
        let first = if source.starts_with('\\u{feff}') { 3 } else { 0 };
        // Line 1 starts at `first`; every other line starts just after a '\\n'.
        let mut line_starts = vec![first as u32];
        line_starts.extend(source.match_indices('\\n').map(|(i, _)| i as u32 + 1));
        Self {
            source,
            line_starts,
            first,
        }
    }

    /// Convert a byte offset to line/column. Out-of-range offsets are clamped.
    pub fn line_col(&self, offset: u32) -> LineCol {
        let mut offset = (offset as usize).clamp(self.first, self.source.len());
        // Never slice through the middle of a multi-byte character.
        while !self.source.is_char_boundary(offset) {
            offset -= 1;
        }
        // Binary search: how many lines start at or before this offset?
        let line = self.line_starts.partition_point(|&s| s as usize <= offset);
        let start = self.line_starts[line - 1] as usize;
        let column = self.source[start..offset].chars().count() + 1;
        LineCol {
            line: line as u32,
            column: column as u32,
        }
    }
}""",
    """/// Byte stride between character-count checkpoints.
const CHECKPOINT_STEP: usize = 256;

/// Count UTF-8 scalar values starting inside `bytes` (leading bytes only).
fn count_chars(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&b| b & 0xC0 != 0x80).count()
}

/// Byte offset of every line start, built once per file.
pub struct LineIndex<'a> {
    source: &'a str,
    line_starts: Vec<u32>,
    /// Running character count at every [`CHECKPOINT_STEP`] byte boundary.
    marks: Vec<usize>,
    /// Where line 1 really begins: after the byte-order mark, if any.
    first: usize,
}

impl<'a> LineIndex<'a> {
    /// Index `source`. Do this once per file, then ask for many positions.
    pub fn new(source: &'a str) -> Self {
        // An invisible byte-order mark (3 bytes) is not part of line 1.
        // The lexer skips it too, so positions agree with what editors show.
        let first = if source.starts_with('\\u{feff}') { 3 } else { 0 };
        // Line 1 starts at `first`; every other line starts just after a '\\n'.
        let mut line_starts = vec![first as u32];
        line_starts.extend(source.match_indices('\\n').map(|(i, _)| i as u32 + 1));
        let mut marks = Vec::with_capacity(source.len() / CHECKPOINT_STEP + 2);
        marks.push(0);
        for chunk in source.as_bytes().chunks(CHECKPOINT_STEP) {
            let next = marks[marks.len() - 1] + count_chars(chunk);
            marks.push(next);
        }
        Self {
            source,
            line_starts,
            marks,
            first,
        }
    }

    /// Count UTF-8 scalar values in `source[..offset]` in bounded time.
    fn count_to(&self, offset: usize) -> usize {
        let block = offset / CHECKPOINT_STEP;
        self.marks[block] + count_chars(&self.source.as_bytes()[block * CHECKPOINT_STEP..offset])
    }

    /// Convert a byte offset to line/column. Out-of-range offsets are clamped.
    pub fn line_col(&self, offset: u32) -> LineCol {
        let mut offset = (offset as usize).clamp(self.first, self.source.len());
        // Never slice through the middle of a multi-byte character.
        while !self.source.is_char_boundary(offset) {
            offset -= 1;
        }
        // Binary search: how many lines start at or before this offset?
        let line = self.line_starts.partition_point(|&s| s as usize <= offset);
        let start = self.line_starts[line - 1] as usize;
        let column = self.count_to(offset) - self.count_to(start) + 1;
        LineCol {
            line: line as u32,
            column: column as u32,
        }
    }
}""",
    "LineIndex checkpoints",
)

# ---------------------------------------------------------------------------
# 2. crates/docmark-lsp/src/position.rs (#1)
# ---------------------------------------------------------------------------
replace_exact(
    "crates/docmark-lsp/src/position.rs",
    """/// Precomputed line-start index for fast UTF-8 byte <-> UTF-16 LSP conversion.
///
/// Build once per document snapshot and reuse for all position queries on that
/// snapshot.
pub struct Utf16Index<'a> {
    source: &'a str,
    line_starts: Vec<usize>,
    first: usize,
}

impl<'a> Utf16Index<'a> {
    /// Build a line index for `source`.
    ///
    /// A leading UTF-8 byte-order mark (`U+FEFF`, 3 bytes) is skipped so line 0
    /// column 0 matches what editors display and what `docmark_core::LineIndex`
    /// reports.
    pub fn new(source: &'a str) -> Self {
        let first = if source.starts_with('\\u{feff}') { 3 } else { 0 };
        let mut line_starts = vec![first];
        line_starts.extend(source.match_indices('\\n').map(|(i, _)| i + 1));
        Self {
            source,
            line_starts,
            first,
        }
    }

    /// Convert a UTF-8 byte offset into a 0-based UTF-16 [`Position`].
    ///
    /// Out-of-range offsets are clamped to `[first, source.len()]` and backed
    /// up to the nearest UTF-8 character boundary.
    pub fn to_position(&self, byte_offset: u32) -> Position {
        let mut offset = (byte_offset as usize).clamp(self.first, self.source.len());
        while !self.source.is_char_boundary(offset) {
            offset -= 1;
        }
        let line_idx = self
            .line_starts
            .partition_point(|&start| start <= offset)
            .saturating_sub(1);
        let line_start = self.line_starts[line_idx];
        let character = self.source[line_start..offset].encode_utf16().count() as u32;
        Position {
            line: line_idx as u32,
            character,
        }
    }""",
    """const CHECKPOINT_STEP: usize = 256;

/// Count UTF-16 code units starting inside `bytes` (each UTF-8 leading byte
/// adds 1; each 4-byte lead `>= 0xF0` adds a second unit for its surrogate pair).
fn count_utf16_units(bytes: &[u8]) -> usize {
    let mut total = 0;
    for &b in bytes {
        if b & 0xC0 != 0x80 {
            total += 1;
            if b >= 0xF0 {
                total += 1;
            }
        }
    }
    total
}

/// Precomputed line-start index for fast UTF-8 byte <-> UTF-16 LSP conversion.
///
/// Build once per document snapshot and reuse for all position queries on that
/// snapshot.
pub struct Utf16Index<'a> {
    source: &'a str,
    line_starts: Vec<usize>,
    marks: Vec<usize>,
    first: usize,
}

impl<'a> Utf16Index<'a> {
    /// Build a line index for `source`.
    ///
    /// A leading UTF-8 byte-order mark (`U+FEFF`, 3 bytes) is skipped so line 0
    /// column 0 matches what editors display and what `docmark_core::LineIndex`
    /// reports.
    pub fn new(source: &'a str) -> Self {
        let first = if source.starts_with('\\u{feff}') { 3 } else { 0 };
        let mut line_starts = vec![first];
        line_starts.extend(source.match_indices('\\n').map(|(i, _)| i + 1));
        let mut marks = Vec::with_capacity(source.len() / CHECKPOINT_STEP + 2);
        marks.push(0);
        for chunk in source.as_bytes().chunks(CHECKPOINT_STEP) {
            let next = marks[marks.len() - 1] + count_utf16_units(chunk);
            marks.push(next);
        }
        Self {
            source,
            line_starts,
            marks,
            first,
        }
    }

    fn count_to(&self, offset: usize) -> usize {
        let block = offset / CHECKPOINT_STEP;
        self.marks[block]
            + count_utf16_units(&self.source.as_bytes()[block * CHECKPOINT_STEP..offset])
    }

    /// Convert a UTF-8 byte offset into a 0-based UTF-16 [`Position`].
    ///
    /// Out-of-range offsets are clamped to `[first, source.len()]` and backed
    /// up to the nearest UTF-8 character boundary.
    pub fn to_position(&self, byte_offset: u32) -> Position {
        let mut offset = (byte_offset as usize).clamp(self.first, self.source.len());
        while !self.source.is_char_boundary(offset) {
            offset -= 1;
        }
        let line_idx = self
            .line_starts
            .partition_point(|&start| start <= offset)
            .saturating_sub(1);
        let line_start = self.line_starts[line_idx];
        let character = (self.count_to(offset) - self.count_to(line_start)) as u32;
        Position {
            line: line_idx as u32,
            character,
        }
    }""",
    "Utf16Index checkpoints",
)

replace_exact(
    "crates/docmark-lsp/src/position.rs",
    """        assert_eq!(
            idx.to_byte_offset(Position {
                line: 10,
                character: 0
            }),
            src.len()
        );
    }
}""",
    """        assert_eq!(
            idx.to_byte_offset(Position {
                line: 10,
                character: 0
            }),
            src.len()
        );
    }

    #[test]
    fn matches_naive_utf16_count_across_checkpoints() {
        let src = format!(
            "{}a\\u{1f600}é{}\\n{}",
            "x".repeat(300),
            "y".repeat(300),
            "\\u{1f600}".repeat(80)
        );
        let idx = Utf16Index::new(&src);
        for (byte_idx, _) in src.char_indices() {
            let pos = idx.to_position(byte_idx as u32);
            let line_start = src[..byte_idx].rfind('\\n').map_or(0, |i| i + 1);
            let expected = src[line_start..byte_idx].encode_utf16().count() as u32;
            assert_eq!(pos.character, expected, "mismatch at byte {byte_idx}");
        }
    }
}""",
    "Utf16Index checkpoint test",
)

# ---------------------------------------------------------------------------
# 3. crates/docmark-lsp/src/protocol.rs (#10)
# ---------------------------------------------------------------------------
replace_exact(
    "crates/docmark-lsp/src/protocol.rs",
    """    /// Method name dispatched by [`crate::Server`].
    pub method: String,""",
    """    /// Method name dispatched by [`crate::Server`]. Empty for responses.
    #[serde(default)]
    pub method: String,""",
    "default Request::method",
)

replace_exact(
    "crates/docmark-lsp/src/protocol.rs",
    """/// Maximum allowed aggregate size for all headers of one LSP message (64 KiB).
pub const MAX_HEADER_TOTAL_BYTES: usize = 64 * 1024;""",
    """/// Maximum allowed aggregate size for all headers of one LSP message (64 KiB).
pub const MAX_HEADER_TOTAL_BYTES: usize = 64 * 1024;
/// Hard ceiling for draining an oversized message body without disconnecting (64 MiB).
pub const MAX_DISCARD_MESSAGE_BYTES: usize = 64 * 1024 * 1024;""",
    "MAX_DISCARD_MESSAGE_BYTES",
)

replace_exact(
    "crates/docmark-lsp/src/protocol.rs",
    """/// Read one `Content-Length`-framed JSON-RPC message from `reader`.
///
/// Returns `Ok(None)` when EOF is reached before the next header block.
/// Returns `io::ErrorKind::InvalidData` if the headers are missing, invalid,
/// oversized, or if the message body is oversized or not valid JSON.
pub fn read_message<R: BufRead>(reader: &mut R) -> io::Result<Option<Request>> {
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
        let trimmed = header.trim_end_matches(&['\\r', '\\n'][..]);
        if trimmed.is_empty() {
            break;
        }

        if let Some((name, value)) = trimmed.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                let len = value.trim().parse::<usize>().map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidData, "invalid Content-Length header")
                })?;
                if len > MAX_MESSAGE_BYTES {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Content-Length exceeds maximum allowed message size",
                    ));
                }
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
}""",
    """pub(crate) enum IncomingMessage {
    Request(Request),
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
        let trimmed = header.trim_end_matches(&['\\r', '\\n'][..]);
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

    let req = serde_json::from_slice::<Request>(&body)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(IncomingMessage::Request(req))
}""",
    "read_message_or_skip",
)

replace_exact(
    "crates/docmark-lsp/src/protocol.rs",
    """        let err = read_message(&mut cursor).expect_err("expected error");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }
}""",
    """        let err = read_message(&mut cursor).expect_err("expected error");
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn accepts_message_without_method_field() {
        let body = r#"{"jsonrpc":"2.0","id":7,"result":null}"#;
        let raw = format!("Content-Length: {}\\r\\n\\r\\n{body}", body.len());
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
        let mut raw = format!("Content-Length: {big_len}\\r\\n\\r\\n").into_bytes();
        raw.extend(vec![b' '; big_len]);
        raw.extend_from_slice(
            format!("Content-Length: {}\\r\\n\\r\\n{follow}", follow.len()).as_bytes(),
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
}""",
    "protocol.rs unit tests",
)

# ---------------------------------------------------------------------------
# 4. crates/docmark-lsp/src/server.rs (#2 and #10)
# ---------------------------------------------------------------------------
replace_exact(
    "crates/docmark-lsp/src/server.rs",
    "use crate::protocol::{read_message, write_message, Notification, Request, Response};",
    """use crate::protocol::{
    read_message_or_skip, write_message, IncomingMessage, Notification, Request, Response,
};""",
    "server.rs protocol import",
)

replace_exact(
    "crates/docmark-lsp/src/server.rs",
    """    pub fn run<R: BufRead, W: Write>(&mut self, reader: &mut R, writer: &mut W) -> io::Result<()> {
        while let Some(req) = read_message(reader)? {
            let should_exit = self.handle_message(req, writer)?;
            if should_exit {
                break;
            }
        }
        Ok(())
    }""",
    """    pub fn run<R: BufRead, W: Write>(&mut self, reader: &mut R, writer: &mut W) -> io::Result<()> {
        loop {
            match read_message_or_skip(reader)? {
                IncomingMessage::Request(req) => {
                    if self.handle_message(req, writer)? {
                        break;
                    }
                }
                IncomingMessage::Oversized => {
                    // We cannot tell which document was updated, so drop all cached copies.
                    self.documents.clear();
                    self.total_bytes = 0;
                }
                IncomingMessage::Eof => break,
            }
        }
        Ok(())
    }""",
    "server.rs run loop",
)

replace_exact(
    "crates/docmark-lsp/src/server.rs",
    '            "initialized" => {}',
    '            "initialized" | "" => {}',
    "ignore empty method",
)

evict_old = """                    match self.store_document(uri, text) {
                        Ok(()) => self.publish_diagnostics(uri, writer)?,
                        Err(msg) => self.publish_limit_error(uri, msg, writer)?,
                    }"""
evict_new = """                    match self.store_document(uri, text) {
                        Ok(()) => self.publish_diagnostics(uri, writer)?,
                        Err(msg) => {
                            if let Some(old) = self.documents.remove(uri) {
                                self.total_bytes = self.total_bytes.saturating_sub(old.len());
                            }
                            self.publish_limit_error(uri, msg, writer)?;
                        }
                    }"""
p = Path("crates/docmark-lsp/src/server.rs")
text = p.read_text(encoding="utf-8")
if text.count(evict_old) != 2:
    raise SystemExit(f"ERROR [evict stale docs]: expected 2 matches, found {text.count(evict_old)}")
p.write_text(text.replace(evict_old, evict_new), encoding="utf-8")
print("  ok: crates/docmark-lsp/src/server.rs (evict stale docs on didOpen/didChange)")

# ---------------------------------------------------------------------------
# 5. crates/docmark-lsp/src/features.rs (#3, #4, #10)
# ---------------------------------------------------------------------------
replace_exact(
    "crates/docmark-lsp/src/features.rs",
    "    if clean.is_empty() || clean.contains(char::is_whitespace) {",
    "    if clean.is_empty() || !clean.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') {",
    "validate rename IDs",
)

replace_exact(
    "crates/docmark-lsp/src/features.rs",
    '                ":::columns\\n$1\\n---\\n$0\\n:::",',
    '                ":::columns\\n$1\\n+++\\n$0\\n:::",',
    "columns snippet separator",
)

replace_exact(
    "crates/docmark-lsp/src/features.rs",
    "    let rel = slice.find(&needle)?;",
    "    let rel = slice.rfind(&needle)?;",
    "find_id_range rfind",
)

replace_exact(
    "crates/docmark-lsp/src/features.rs",
    """        assert_eq!(meta_items[0]["label"], "@meta");
        let _ = idx;
    }
}""",
    """        assert_eq!(meta_items[0]["label"], "@meta");
        let _ = idx;
    }

    #[test]
    fn rename_rejects_invalid_ids_and_targets_url_not_label() {
        let src = "# Old {#old}\\n\\n[see (#old) here](#old)\\n";
        let (doc, _) = check(src);
        let idx = Utf16Index::new(src);
        let uri = "file:///dup.dmk";
        let pos = Position {
            line: 0,
            character: 2,
        };

        assert!(rename(uri, src, &doc, &idx, pos, "a}b)").is_none());
        assert!(rename(uri, src, &doc, &idx, pos, "bad/id").is_none());

        let edit = rename(uri, src, &doc, &idx, pos, "new-id").expect("expected edit");
        let edits = edit["changes"][uri].as_array().expect("expected array");
        assert_eq!(edits.len(), 2);
        // The link edit must point at `(#old)` at the end, not inside `[see (#old) here]`.
        let link_start = edits[1]["range"]["start"]["character"].as_u64().unwrap();
        assert_eq!(
            link_start,
            src.lines().nth(2).unwrap().rfind("#old").unwrap() as u64 + 1
        );
    }

    #[test]
    fn columns_completion_uses_plus_separator() {
        let (doc, _) = check("");
        let src = ":::";
        let idx = Utf16Index::new(src);
        let items = completion(
            src,
            &doc,
            &idx,
            Position {
                line: 0,
                character: 3,
            },
        );
        let cols = items.iter().find(|i| i["label"] == ":::columns").unwrap();
        let text = cols["insertText"].as_str().unwrap();
        assert!(text.contains("\\n+++\\n"));
        assert!(!text.contains("\\n---\\n"));
    }
}""",
    "features.rs unit tests",
)
PYEOF

if [[ "${SKIP_CARGO:-0}" != "1" ]]; then
  echo "==> Running workspace checks"
  cargo fmt --all
  cargo fmt --all --check
  cargo clippy --workspace --all-targets --locked -- -D warnings
  cargo test --workspace --locked
  cargo doc --workspace --no-deps --locked
fi

echo
echo "==> Done! Review with 'git status' and 'git diff --stat', then commit & push:"
echo "    git add -A"
echo "    git commit -m \"fix: audit fixes for core LineIndex and docmark-lsp\""
echo "    git push -u origin fix/audit-core-lsp"