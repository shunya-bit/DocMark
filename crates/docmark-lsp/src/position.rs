//! Conversion between DocMark UTF-8 byte offsets and LSP UTF-16 positions.
//!
//! DocMark spans store half-open UTF-8 byte offsets (`u32`), whereas LSP
//! positions are 0-based `(line, character)` pairs where `character` counts
//! UTF-16 code units. Characters outside the Basic Multilingual Plane (such as
//! `U+1F600`) occupy 4 bytes in UTF-8 and 2 code units in UTF-16.

use docmark_core::Span;
use serde::{Deserialize, Serialize};

/// LSP `Position` using 0-based line numbers and UTF-16 code unit offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    /// 0-based line number.
    pub line: u32,
    /// 0-based UTF-16 code unit offset from the start of the line.
    pub character: u32,
}

/// LSP `Range` representing the half-open interval `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    /// Inclusive start position.
    pub start: Position,
    /// Exclusive end position.
    pub end: Position,
}

const CHECKPOINT_STEP: usize = 256;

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
        let first = if source.starts_with('\u{feff}') { 3 } else { 0 };
        let mut line_starts = vec![first];
        line_starts.extend(source.match_indices('\n').map(|(i, _)| i + 1));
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
    }

    /// Convert a DocMark [`Span`] into an LSP [`Range`].
    pub fn to_range(&self, span: Span) -> Range {
        Range {
            start: self.to_position(span.start),
            end: self.to_position(span.end),
        }
    }

    /// Convert a 0-based UTF-16 [`Position`] back into a UTF-8 byte offset.
    ///
    /// Positions past the end of a line clamp to the end of that line (before
    /// `\r` or `\n`). Positions past the last line clamp to `source.len()`.
    pub fn to_byte_offset(&self, pos: Position) -> usize {
        let line_idx = pos.line as usize;
        if line_idx >= self.line_starts.len() {
            return self.source.len();
        }
        let line_start = self.line_starts[line_idx];
        let line_end = self
            .line_starts
            .get(line_idx + 1)
            .copied()
            .unwrap_or(self.source.len());
        let line = &self.source[line_start..line_end];

        let mut utf16_seen = 0u32;
        for (byte_rel, ch) in line.char_indices() {
            if utf16_seen >= pos.character || ch == '\n' || ch == '\r' {
                return line_start + byte_rel;
            }
            utf16_seen += ch.len_utf16() as u32;
        }
        line_start + line.trim_end_matches(&['\r', '\n'][..]).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_ascii_and_crlf_lines() {
        let src = "hello\r\nworld";
        let idx = Utf16Index::new(src);
        assert_eq!(
            idx.to_position(0),
            Position {
                line: 0,
                character: 0
            }
        );
        assert_eq!(
            idx.to_position(5),
            Position {
                line: 0,
                character: 5
            }
        );
        assert_eq!(
            idx.to_position(7),
            Position {
                line: 1,
                character: 0
            }
        );
        assert_eq!(
            idx.to_byte_offset(Position {
                line: 0,
                character: 99
            }),
            5
        );
        assert_eq!(
            idx.to_byte_offset(Position {
                line: 1,
                character: 3
            }),
            10
        );
    }

    #[test]
    fn converts_utf16_surrogate_pair_and_bom() {
        // BOM (3 bytes) + 'a' (1 byte, 1 UTF-16 unit) + U+1F600 (4 bytes, 2 UTF-16 units)
        // + 'b' (1 byte) + '\n' (1 byte) + "next"
        let src = "\u{feff}a\u{1f600}b\nnext";
        let idx = Utf16Index::new(src);
        let pos_after_pair = idx.to_position(8);
        assert_eq!(
            pos_after_pair,
            Position {
                line: 0,
                character: 3
            }
        );
        assert_eq!(idx.to_byte_offset(pos_after_pair), 8);
        assert_eq!(
            idx.to_position(10),
            Position {
                line: 1,
                character: 0
            }
        );
    }

    #[test]
    fn clamps_mid_character_and_out_of_bounds_offsets() {
        let src = "a\u{1f600}b";
        let idx = Utf16Index::new(src);
        // Byte 2 falls inside the 4-byte sequence starting at byte 1.
        assert_eq!(
            idx.to_position(2),
            Position {
                line: 0,
                character: 1
            }
        );
        assert_eq!(
            idx.to_position(999),
            Position {
                line: 0,
                character: 4
            }
        );
        assert_eq!(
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
            "{}a\u{1f600}é{}\n{}",
            "x".repeat(300),
            "y".repeat(300),
            "\u{1f600}".repeat(80)
        );
        let idx = Utf16Index::new(&src);
        for (byte_idx, _) in src.char_indices() {
            let pos = idx.to_position(byte_idx as u32);
            let line_start = src[..byte_idx].rfind('\n').map_or(0, |i| i + 1);
            let expected = src[line_start..byte_idx].encode_utf16().count() as u32;
            assert_eq!(pos.character, expected, "mismatch at byte {byte_idx}");
        }
    }
}
