//! Source positions.
//!
//! Nodes store only byte offsets (cheap to copy). Line and column are
//! computed on demand, usually only when printing an error.

use serde::{Deserialize, Serialize};

/// A half-open byte range `start..end` in the source.
/// `u32` keeps it small; the parser must reject files over 4 GiB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    /// First byte of the range.
    pub start: u32,
    /// One past the last byte of the range.
    pub end: u32,
}

impl Span {
    /// Build a span. Debug builds panic if `start > end`, to catch parser bugs.
    pub fn new(start: u32, end: u32) -> Self {
        debug_assert!(start <= end, "span ends before it starts");
        Self { start, end }
    }

    /// Smallest span that covers both `self` and `other`.
    pub fn merge(self, other: Span) -> Span {
        Span::new(self.start.min(other.start), self.end.max(other.end))
    }
}

/// Human-facing position. Both numbers start at 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineCol {
    /// Line number, counting from 1.
    pub line: u32,
    /// Column number, counting from 1.
    /// Counted in characters, not bytes, so non-ASCII text reports correctly.
    pub column: u32,
}

/// Byte stride between character-count checkpoints.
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
        let first = if source.starts_with('\u{feff}') { 3 } else { 0 };
        // Line 1 starts at `first`; every other line starts just after a '\n'.
        let mut line_starts = vec![first as u32];
        line_starts.extend(source.match_indices('\n').map(|(i, _)| i as u32 + 1));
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
}
