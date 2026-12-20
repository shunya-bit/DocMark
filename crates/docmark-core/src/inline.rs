//! Inline parser: `**bold**`, `*italic*`, `~~strike~~`, `` `code` ``,
//! `[label](url)`, `![alt](url)` and backslash escapes.
//!
//! It reads the text once, keeping a stack of markers that are still open.
//! A marker that never closes is plain text, so this can never fail.
//!
//! Every node carries the exact source bytes it came from. The text being
//! parsed is not always a plain slice of the file (wrapped lines are joined,
//! `\|` in a table cell loses its backslash), so a `SourceMap` translates
//! positions in the text back to positions in the file.

use crate::ast::Inline;
use crate::span::Span;
use std::collections::HashMap;

/// Limit on open markers. It keeps the tree shallow and parsing fast.
const MAX_OPEN: usize = 16;
/// Longest link target. It stops hostile input from causing slow rescans.
const MAX_URL: usize = 2048;

/// Translates byte positions in the text being parsed into positions in the
/// source file. It is a list of `(text offset, source offset)` points, sorted
/// by text offset; between two points the bytes are contiguous in both.
#[derive(Debug, Clone)]
pub(crate) struct SourceMap {
    points: Vec<(u32, u32)>,
}

impl SourceMap {
    /// The text sits in the file exactly as it is, starting at byte `base`.
    pub(crate) fn identity(base: u32) -> Self {
        Self {
            points: vec![(0, base)],
        }
    }

    /// A map from explicit points. The first point must be at text offset 0.
    pub(crate) fn from_points(points: Vec<(u32, u32)>) -> Self {
        debug_assert!(points.first().is_some_and(|&(text, _)| text == 0));
        Self { points }
    }

    /// The map for the same text with its first `lead` bytes removed.
    pub(crate) fn skip(&self, lead: usize) -> Self {
        let mut points = vec![(0, self.at(lead))];
        points.extend(
            self.points
                .iter()
                .filter(|&&(text, _)| text as usize > lead)
                .map(|&(text, source)| (text - lead as u32, source)),
        );
        Self { points }
    }

    /// The source position of a text offset.
    fn at(&self, offset: usize) -> u32 {
        let known = self
            .points
            .partition_point(|&(text, _)| text as usize <= offset);
        let (text, source) = self.points[known.saturating_sub(1)];
        source + (offset as u32 - text)
    }

    /// The source range of the text range `start..end`.
    fn span(&self, start: usize, end: usize) -> Span {
        let (from, to) = (self.at(start), self.at(end));
        Span::new(from, to.max(from))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Marker {
    Root,
    Bold,
    Italic,
    Strike,
    Link,
    Image,
}

impl Marker {
    /// How the marker looks in the source.
    fn literal(self) -> &'static str {
        match self {
            Marker::Root => "",
            Marker::Bold => "**",
            Marker::Italic => "*",
            Marker::Strike => "~~",
            Marker::Link => "[",
            Marker::Image => "![",
        }
    }
}

/// One open marker and what has been read inside it.
struct Frame {
    marker: Marker,
    /// Text offset of the opening marker.
    start: usize,
    out: Vec<Inline>,
}

/// Turn one piece of text into inline nodes. Spans are relative to `text`.
pub fn parse_inlines(text: &str) -> Vec<Inline> {
    parse_inlines_at(text, &SourceMap::identity(0))
}

/// Turn text into inline nodes, with spans translated by `map`.
pub(crate) fn parse_inlines_at(text: &str, map: &SourceMap) -> Vec<Inline> {
    let mut parser = Parser {
        text,
        map,
        // The first frame is the result itself and is never removed.
        stack: vec![Frame {
            marker: Marker::Root,
            start: 0,
            out: Vec::new(),
        }],
        runs: None,
    };
    parser.run();
    parser.finish()
}

struct Parser<'a> {
    text: &'a str,
    map: &'a SourceMap,
    stack: Vec<Frame>,
    /// Where the backtick runs are, found once and only if needed.
    runs: Option<HashMap<usize, Vec<usize>>>,
}

impl Parser<'_> {
    fn run(&mut self) {
        let text = self.text;
        let mut pos = 0;
        while let Some(c) = text[pos..].chars().next() {
            let rest = &text[pos..];
            match c {
                '\\' => match rest[1..].chars().next() {
                    // A backslash makes the next punctuation mark ordinary.
                    Some(next) if next.is_ascii_punctuation() => {
                        self.push_text(&rest[1..2], pos, pos + 2);
                        pos += 2;
                    }
                    _ => {
                        self.push_text("\\", pos, pos + 1);
                        pos += 1;
                    }
                },
                '`' => pos += self.code(pos),
                '*' => pos += self.star(pos),
                '~' if rest.starts_with("~~") => pos += self.delimiter(pos, Marker::Strike),
                '[' => {
                    self.open(Marker::Link, pos);
                    pos += 1;
                }
                '!' if rest.starts_with("![") => {
                    self.open(Marker::Image, pos);
                    pos += 2;
                }
                ']' => pos += self.close_link(pos),
                _ => {
                    let len = c.len_utf8();
                    self.push_text(&rest[..len], pos, pos + len);
                    pos += len;
                }
            }
        }
    }

    /// Whatever is still open was never closed: it becomes plain text.
    fn finish(mut self) -> Vec<Inline> {
        while self.stack.len() > 1 {
            let top = self.stack.len() - 1;
            self.flatten(top);
        }
        self.stack.pop().map(|f| f.out).unwrap_or_default()
    }

    /// Code wins over everything: nothing inside it is formatted.
    /// A run of N backticks is closed by the next run of exactly N, so
    /// ``a`b`` can contain a single backtick. Returns the bytes used.
    fn code(&mut self, pos: usize) -> usize {
        let text = self.text;
        let run = text[pos..].bytes().take_while(|&b| b == b'`').count();
        let close = {
            let runs = self.runs.get_or_insert_with(|| backtick_runs(text));
            closing_run(runs, pos + run, run)
        };
        match close {
            Some(close) => {
                let node = Inline::Code {
                    text: code_content(&text[pos + run..close]),
                    span: self.map.span(pos, close + run),
                };
                self.push(node);
                close + run - pos
            }
            None => {
                // No partner: the whole run is plain text.
                self.push_text(&text[pos..pos + run], pos, pos + run);
                run
            }
        }
    }

    /// Handle `*` or `**`. Returns the number of bytes used.
    fn star(&mut self, pos: usize) -> usize {
        let text = self.text;
        let rest = &text[pos..];
        let mut marker = if rest.starts_with("**") {
            Marker::Bold
        } else {
            Marker::Italic
        };
        // In "***", close the inner italic before the outer bold.
        let italic_on_top = self
            .stack
            .last()
            .is_some_and(|f| f.marker == Marker::Italic);
        if touches_before(text, pos) && italic_on_top && rest.starts_with("***") {
            marker = Marker::Italic;
        }
        self.delimiter(pos, marker)
    }

    /// Handle a paired marker (`*`, `**`, `~~`): close a matching open one,
    /// open a new one, or keep it as text. Returns the bytes used.
    fn delimiter(&mut self, pos: usize, marker: Marker) -> usize {
        let text = self.text;
        let len = marker.literal().len();
        // A closer must touch the text before it; an opener the text after it.
        let after_text = touches_before(text, pos);
        let before_text = text[pos + len..]
            .chars()
            .next()
            .is_some_and(|c| !c.is_whitespace());

        if after_text {
            let found = self.stack.iter().rposition(|f| f.marker == marker);
            // Empty pairs like "****" stay as text.
            let found =
                found.filter(|&i| i + 1 < self.stack.len() || !self.stack[i].out.is_empty());
            if let Some(i) = found {
                while self.stack.len() > i + 1 {
                    let top = self.stack.len() - 1;
                    self.flatten(top);
                }
                if let Some(frame) = self.stack.pop() {
                    let span = self.map.span(frame.start, pos + len);
                    let children = frame.out;
                    let node = match marker {
                        Marker::Bold => Inline::Bold { children, span },
                        Marker::Strike => Inline::Strike { children, span },
                        _ => Inline::Italic { children, span },
                    };
                    self.push(node);
                }
                return len;
            }
        }
        if before_text {
            self.open(marker, pos);
        } else {
            self.push_text(marker.literal(), pos, pos + len);
        }
        len
    }

    /// Handle `]`, which may finish a link or an image.
    /// Returns the number of bytes used.
    fn close_link(&mut self, pos: usize) -> usize {
        let text = self.text;
        let is_opener = |f: &Frame| matches!(f.marker, Marker::Link | Marker::Image);
        let Some(mut i) = self.stack.iter().rposition(is_opener) else {
            self.push_text("]", pos, pos + 1);
            return 1;
        };
        while self.stack.len() > i + 1 {
            let top = self.stack.len() - 1;
            self.flatten(top);
        }
        let Some((url, used)) = link_target(&text[pos + 1..]) else {
            // Just brackets, not a link.
            self.flatten(i);
            self.push_text("]", pos, pos + 1);
            return 1;
        };
        let is_image = self.stack[i].marker == Marker::Image;
        // Links cannot contain links, so outer "[" markers become text.
        // (An image may sit inside a link: `[![logo](a.png)](home)`.)
        if !is_image {
            while let Some(outer) = self.stack[..i]
                .iter()
                .rposition(|f| f.marker == Marker::Link)
            {
                self.flatten(outer);
                i -= 1;
            }
        }
        if let Some(frame) = self.stack.pop() {
            let span = self.map.span(frame.start, pos + 1 + used);
            let node = if is_image {
                Inline::Image {
                    alt: plain_text(&frame.out),
                    url,
                    span,
                }
            } else {
                Inline::Link {
                    label: frame.out,
                    url,
                    span,
                }
            };
            self.push(node);
        }
        1 + used
    }

    /// Start a new frame, or keep the marker as text if too many are open.
    fn open(&mut self, marker: Marker, pos: usize) {
        if self.stack.len() > MAX_OPEN {
            self.push_text(marker.literal(), pos, pos + marker.literal().len());
        } else {
            self.stack.push(Frame {
                marker,
                start: pos,
                out: Vec::new(),
            });
        }
    }

    /// Give up on the frame at `i`: its marker becomes ordinary text.
    fn flatten(&mut self, i: usize) {
        let frame = self.stack.remove(i);
        let literal = frame.marker.literal();
        let span = self.map.span(frame.start, frame.start + literal.len());
        let target = &mut self.stack[i - 1].out;
        append_text(target, literal, span);
        for node in frame.out {
            match node {
                Inline::Text { text, span } => append_text(target, &text, span),
                other => target.push(other),
            }
        }
    }

    /// Add a node to the innermost frame.
    fn push(&mut self, node: Inline) {
        if let Some(frame) = self.stack.last_mut() {
            frame.out.push(node);
        }
    }

    /// Add text to the innermost frame. `start..end` is where it came from
    /// in the text being parsed (an escape like `\*` is 2 bytes for 1 char).
    fn push_text(&mut self, text: &str, start: usize, end: usize) {
        let span = self.map.span(start, end);
        if let Some(frame) = self.stack.last_mut() {
            append_text(&mut frame.out, text, span);
        }
    }
}

/// Does a non-space character come right before `pos`?
fn touches_before(text: &str, pos: usize) -> bool {
    text[..pos]
        .chars()
        .next_back()
        .is_some_and(|c| !c.is_whitespace())
}

/// Join neighbouring text, so "a" + "b" is one node.
fn append_text(out: &mut Vec<Inline>, text: &str, span: Span) {
    match out.last_mut() {
        Some(Inline::Text {
            text: last,
            span: last_span,
        }) => {
            last.push_str(text);
            *last_span = last_span.merge(span);
        }
        _ if !text.is_empty() => out.push(Inline::Text {
            text: text.to_string(),
            span,
        }),
        _ => {}
    }
}

/// Start offsets of every run of backticks, grouped by run length.
fn backtick_runs(text: &str) -> HashMap<usize, Vec<usize>> {
    let bytes = text.as_bytes();
    let mut runs: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let start = i;
            while i < bytes.len() && bytes[i] == b'`' {
                i += 1;
            }
            runs.entry(i - start).or_default().push(start);
        } else {
            i += 1;
        }
    }
    runs
}

/// Start of the first run of exactly `len` backticks at or after `from`.
fn closing_run(runs: &HashMap<usize, Vec<usize>>, from: usize, len: usize) -> Option<usize> {
    let starts = runs.get(&len)?;
    starts.get(starts.partition_point(|&s| s < from)).copied()
}

/// The text of a code span. One space on each side is dropped when both are
/// there (so `` ` `a` ` `` can show a leading backtick), unless it is all spaces.
fn code_content(raw: &str) -> String {
    let padded = raw.len() >= 2
        && raw.starts_with(' ')
        && raw.ends_with(' ')
        && raw.chars().any(|c| c != ' ');
    if padded {
        raw[1..raw.len() - 1].to_string()
    } else {
        raw.to_string()
    }
}

/// The text of some inlines with all formatting removed (for image `alt`).
fn plain_text(items: &[Inline]) -> String {
    let mut text = String::new();
    for item in items {
        match item {
            Inline::Text { text: t, .. } | Inline::Code { text: t, .. } => text.push_str(t),
            Inline::Bold { children, .. }
            | Inline::Italic { children, .. }
            | Inline::Strike { children, .. } => text.push_str(&plain_text(children)),
            Inline::Link { label, .. } => text.push_str(&plain_text(label)),
            Inline::Image { alt, .. } => text.push_str(alt),
        }
    }
    text
}

/// Read `(url)`. Returns the URL and the bytes used, brackets included.
/// The URL may hold balanced brackets and backslash escapes such as `\)`,
/// but no whitespace. It must not be empty.
fn link_target(input: &str) -> Option<(String, usize)> {
    let body = input.strip_prefix('(')?;
    let mut url = String::new();
    let mut depth = 0usize;
    let mut chars = body.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if i > MAX_URL || c.is_whitespace() {
            return None;
        }
        match c {
            '\\' => match chars.peek() {
                Some(&(_, next)) if next.is_ascii_punctuation() => {
                    url.push(next);
                    chars.next();
                }
                _ => url.push(c),
            },
            '(' => {
                depth += 1;
                url.push(c);
            }
            ')' if depth > 0 => {
                depth -= 1;
                url.push(c);
            }
            ')' => return (!url.is_empty()).then_some((url, i + 2)),
            _ => url.push(c),
        }
    }
    None
}
