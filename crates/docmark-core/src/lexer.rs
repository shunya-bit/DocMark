//! Lexer: labels every line of a `.dm` file with what it looks like.
//!
//! It works one line at a time and has no memory, so it can never fail.
//! Context is the parser's job: a `# title` inside a `:::code` block is
//! still labelled `Heading` here, and the parser reads it as raw text
//! by using the line's `span`.

use crate::span::Span;

/// What one line looks like. Spans inside point into the whole source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// Empty, or only whitespace.
    Blank,
    /// `@meta {`
    MetaStart,
    /// `## Title {#id}`
    Heading {
        level: u8,
        text: Span,
        id: Option<Span>,
    },
    /// `:::callout [type="info"]`
    FenceOpen {
        colons: u32,
        name: Span,
        /// Everything after the name. The parser validates it.
        attrs: Span,
    },
    /// `:::` on its own.
    FenceClose { colons: u32 },
    /// `- item`, `* item` or `1. item`
    ListItem { ordered: bool, text: Span },
    /// `+++`, which separates columns.
    ColumnBreak,
    /// Anything else, including table rows and `@meta` entries.
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub kind: LineKind,
    /// The whole line, without its line ending.
    pub span: Span,
    /// Number of leading spaces (used for nested lists).
    pub indent: u32,
}

/// Split `source` into labelled lines.
/// The caller must reject sources over `u32::MAX` bytes.
pub fn lex(source: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    // Skip the invisible byte-order mark some Windows editors add.
    let mut offset = if source.starts_with('\u{feff}') { 3 } else { 0 };

    for raw in source[offset..].split_inclusive('\n') {
        // Drop "\n" or "\r\n" from the end.
        let line = raw.strip_suffix('\n').unwrap_or(raw);
        let line = line.strip_suffix('\r').unwrap_or(line);

        let indent = line.len() - line.trim_start_matches(' ').len();
        lines.push(Line {
            kind: classify(line, indent, offset),
            span: span(offset, offset + line.len()),
            indent: indent as u32,
        });
        offset += raw.len();
    }
    lines
}

fn span(start: usize, end: usize) -> Span {
    Span::new(start as u32, end as u32)
}

/// Decide the kind of one line. `base` is where the line starts in the file.
fn classify(line: &str, indent: usize, base: usize) -> LineKind {
    if line.trim().is_empty() {
        return LineKind::Blank;
    }
    // Trailing whitespace never changes the meaning of a line.
    let line = line.trim_end();

    // List items are the only construct that may be indented.
    if let Some(item) = list_item(line, indent, base) {
        return item;
    }
    match line {
        "+++" => return LineKind::ColumnBreak,
        "@meta {" => return LineKind::MetaStart,
        _ => {}
    }
    heading(line, base)
        .or_else(|| fence(line, base))
        .unwrap_or(LineKind::Text)
}

fn list_item(line: &str, indent: usize, base: usize) -> Option<LineKind> {
    // `get` instead of slicing: an odd indent must not cause a panic.
    let rest = line.get(indent..)?;
    let (ordered, marker_len) = if rest.starts_with("- ") || rest.starts_with("* ") {
        (false, 2)
    } else {
        // Ordered items are one or more digits followed by ". ".
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits == 0 || !rest[digits..].starts_with(". ") {
            return None;
        }
        (true, digits + 2)
    };
    let text = span(base + indent + marker_len, base + line.len());
    Some(LineKind::ListItem { ordered, text })
}

fn heading(line: &str, base: usize) -> Option<LineKind> {
    let level = line.len() - line.trim_start_matches('#').len();
    let rest = &line[level..];
    // "#tag" is ordinary text: a space must follow the hashes.
    if !(1..=6).contains(&level) || !(rest.is_empty() || rest.starts_with(' ')) {
        return None;
    }
    let start = level + (rest.len() - rest.trim_start().len());
    let mut end = line.len();
    let mut id = None;

    // Look for a trailing " {#custom-id}".
    if let Some(open) = line.rfind(" {#") {
        if let Some(name) = line[open + 3..].strip_suffix('}') {
            let valid = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
            if !name.is_empty() && name.chars().all(valid) {
                id = Some(span(base + open + 3, base + line.len() - 1));
                end = line[..open].trim_end().len();
            }
        }
    }
    Some(LineKind::Heading {
        level: level as u8,
        // `max` covers a heading that has an id but no title.
        text: span(base + start, base + end.max(start)),
        id,
    })
}

fn fence(line: &str, base: usize) -> Option<LineKind> {
    let colons = line.len() - line.trim_start_matches(':').len();
    if colons < 3 {
        return None;
    }
    let rest = &line[colons..];
    if rest.is_empty() {
        return Some(LineKind::FenceClose {
            colons: colons as u32,
        });
    }
    // The type name is the run of ASCII letters right after the colons.
    let name_len = rest.len()
        - rest
            .trim_start_matches(|c: char| c.is_ascii_alphabetic())
            .len();
    if name_len == 0 {
        return None;
    }
    let after = &rest[name_len..];
    let attrs_start = colons + name_len + (after.len() - after.trim_start().len());
    Some(LineKind::FenceOpen {
        colons: colons as u32,
        name: span(base + colons, base + colons + name_len),
        attrs: span(base + attrs_start, base + line.len()),
    })
}
