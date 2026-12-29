//! Block parser: turns the lexer's labelled lines into a `Document`.
//!
//! It never stops at the first mistake. Each problem becomes a `Diagnostic`
//! and parsing carries on. Text inside blocks goes to the inline parser.

use crate::ast::{
    Alignment, Block, CalloutKind, Document, Inline, ListItem, MetaBlock, MetaValue, SCHEMA_VERSION,
};
use crate::diagnostic::{Code, Diagnostic};
use crate::inline::{parse_inlines_at, SourceMap};
use crate::lexer::{lex, lex_line, Line, LineKind};
use crate::span::Span;
use std::collections::BTreeMap;

/// Limit on nested blocks, so hostile input cannot overflow the stack.
const MAX_DEPTH: usize = 32;

/// Maximum supported source size in bytes (spans use 32-bit offsets).
pub const MAX_SOURCE_BYTES: usize = u32::MAX as usize;

/// Error returned when input exceeds [`MAX_SOURCE_BYTES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceTooLarge {
    /// Actual byte length of the rejected input.
    pub len: usize,
    /// Maximum supported byte length.
    pub limit: usize,
}

impl std::fmt::Display for SourceTooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "file is too large ({} bytes; limit is {} bytes)",
            self.len, self.limit
        )
    }
}

impl std::error::Error for SourceTooLarge {}

/// Validate that a source length fits within 32-bit [`Span`] offsets.
pub fn check_source_len(len: usize) -> Result<(), SourceTooLarge> {
    if len <= MAX_SOURCE_BYTES {
        Ok(())
    } else {
        Err(SourceTooLarge {
            len,
            limit: MAX_SOURCE_BYTES,
        })
    }
}

/// Parse a whole file, returning [`SourceTooLarge`] if it exceeds [`MAX_SOURCE_BYTES`].
pub fn try_parse(source: &str) -> Result<(Document, Vec<Diagnostic>), SourceTooLarge> {
    check_source_len(source.len())?;
    let mut parser = Parser {
        source,
        lines: lex(source),
        pos: 0,
        fences: Vec::new(),
        depth_base: 0,
        splitting: false,
        late_meta: None,
        diagnostics: Vec::new(),
    };

    // `@meta` only counts if it is the first non-blank line.
    parser.skip_blank();
    let mut meta = match parser.peek() {
        Some(line) if line.kind == LineKind::MetaStart => Some(parser.meta(false)),
        _ => None,
    };

    let mut blocks = Vec::new();
    while parser.pos < parser.lines.len() {
        parser.block(&mut blocks);
    }
    // A header found too late is reported (DM001) but still used, unless a
    // proper one came first.
    if meta.is_none() {
        meta = parser.late_meta.take();
    }
    Ok((
        Document {
            version: SCHEMA_VERSION,
            meta,
            blocks,
        },
        parser.diagnostics,
    ))
}

/// Parse a whole file. Always returns a tree, plus any problems found.
///
/// If the source exceeds [`MAX_SOURCE_BYTES`], returns an empty document with
/// an error diagnostic instead of panicking.
pub fn parse(source: &str) -> (Document, Vec<Diagnostic>) {
    match try_parse(source) {
        Ok(result) => result,
        Err(err) => (
            Document {
                version: SCHEMA_VERSION,
                meta: None,
                blocks: Vec::new(),
            },
            vec![Diagnostic::error(
                Code::DM012,
                err.to_string(),
                Span::new(0, 0),
            )],
        ),
    }
}

struct Parser<'a> {
    source: &'a str,
    lines: Vec<Line>,
    /// Index of the next unread line.
    pos: usize,
    /// Colon counts of the container blocks that are still open.
    fences: Vec<u32>,
    /// Nesting depth outside the current quote, so that blocks and quotes
    /// share one limit.
    depth_base: usize,
    /// Is the block being read directly inside `:::columns`? Only there does
    /// a `+++` line start a new column; everywhere else it is plain text.
    splitting: bool,
    /// The first `@meta` header found after other content (see `DM001`).
    late_meta: Option<MetaBlock>,
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<Line> {
        self.lines.get(self.pos).copied()
    }

    /// The source text behind a span.
    fn text(&self, span: Span) -> &'a str {
        &self.source[span.start as usize..span.end as usize]
    }

    fn error(&mut self, code: Code, message: impl Into<String>, span: Span) {
        self.diagnostics
            .push(Diagnostic::error(code, message, span));
    }

    fn skip_blank(&mut self) {
        while self.peek().is_some_and(|l| l.kind == LineKind::Blank) {
            self.pos += 1;
        }
    }

    /// Read one block (or one blank or bad line) and push it onto `out`.
    /// Every path moves `pos` forward, so parsing always ends.
    fn block(&mut self, out: &mut Vec<Block>) {
        let Some(line) = self.peek() else { return };
        match line.kind {
            LineKind::Blank => self.pos += 1,
            LineKind::Heading { level, text, id } => {
                self.pos += 1;
                out.push(Block::Heading {
                    level,
                    id: id.map(|s| self.text(s).to_string()),
                    inlines: parse_inlines_at(self.text(text), &SourceMap::identity(text.start)),
                    span: line.span,
                });
            }
            LineKind::ListItem { ordered, .. } => {
                let list = self.list(line.indent, ordered);
                out.push(list);
            }
            LineKind::FenceOpen {
                colons,
                name,
                attrs,
            } => self.fenced(line, colons, name, attrs, out),
            LineKind::FenceClose { .. } => {
                self.pos += 1;
                self.error(Code::DM011, "Closing fence has no opener", line.span);
            }
            LineKind::MetaStart => {
                // Only accept late @meta at the top level; indide quote,
                // callout, columns, or lists it stays ordinary text.
                if self.depth_base == 0 && self.fences.is_empty() {
                    self.error(Code::DM001, "@meta must come first", line.span);
                    let late = self.meta(true);
                    self.late_meta.get_or_insert(late);
                } else {
                    let text = self.text(line.span);
                    out.push(Block::Paragraph {
                        inlines: parse_inlines_at(text, &SourceMap::identity(line.span.start)),
                        span: line.span,
                    });
                    self.pos += 1;
                }
            }
            LineKind::Rule => {
                self.pos += 1;
                out.push(Block::Rule { span: line.span });
            }
            LineKind::Quote { .. } => self.quote(out),
            LineKind::Text | LineKind::ColumnBreak => out.push(self.paragraph()),
        }
    }

    /// Join neighbouring text lines into one paragraph.
    fn paragraph(&mut self) -> Block {
        let mut span = self.lines[self.pos].span;
        let mut pieces = Vec::new();
        while let Some(line) = self.peek() {
            let is_break = line.kind == LineKind::ColumnBreak;
            // Inside columns, "+++" belongs to the columns block.
            let text_like =
                line.kind == LineKind::Text || (is_break && (pieces.is_empty() || !self.splitting));
            if !text_like {
                break;
            }
            span = span.merge(line.span);
            pieces.push(line.span);
            self.pos += 1;
        }
        Block::Paragraph {
            inlines: self.inlines_of_lines(&pieces),
            span,
        }
    }

    /// Parse the text of several source lines as one run of inlines. Each
    /// line is trimmed and the lines are joined with newlines, but every node
    /// still gets the exact bytes it came from.
    fn inlines_of_lines(&self, lines: &[Span]) -> Vec<Inline> {
        if lines.is_empty() {
            return Vec::new();
        }
        let mut text = String::new();
        let mut points = Vec::new();
        for (index, &line) in lines.iter().enumerate() {
            let raw = self.text(line);
            let lead = raw.len() - raw.trim_start().len();
            if index > 0 {
                text.push('\n');
            }
            points.push((text.len() as u32, line.start + lead as u32));
            text.push_str(raw.trim());
        }
        parse_inlines_at(&text, &SourceMap::from_points(points))
    }

    /// A run of `>` lines becomes one quote. The text after each `>` is
    /// labelled again and parsed like a small document of its own, so a
    /// quote can hold headings, lists, code, other quotes and so on.
    fn quote(&mut self, out: &mut Vec<Block>) {
        let mut inner = Vec::new();
        let mut span = self.lines[self.pos].span;
        while let Some(line) = self.peek() {
            let LineKind::Quote { content } = line.kind else {
                break;
            };
            self.pos += 1;
            span = span.merge(line.span);
            // Same bytes in the same file, so spans stay exact.
            inner.push(lex_line(
                self.source,
                content.start as usize,
                line.span.end as usize,
            ));
        }

        if self.depth_base + self.fences.len() >= MAX_DEPTH {
            self.error(Code::DM012, "Quotes are nested too deeply", span);
            // Keep the text (without the first `>` level) as a plain paragraph.
            let spans: Vec<Span> = inner.iter().map(|l| l.span).collect();
            out.push(Block::Paragraph {
                inlines: self.inlines_of_lines(&spans),
                span,
            });
            return;
        }

        let children = self.parse_nested(inner);
        out.push(Block::Quote { children, span });
    }

    /// Parse some lines as a small document of their own, with fresh state,
    /// then put the outer state back. Quotes and list items use this: the
    /// lines were labelled again after removing their markers or indentation,
    /// so they point at the real bytes of the file.
    fn parse_nested(&mut self, lines: Vec<Line>) -> Vec<Block> {
        let outer_lines = std::mem::replace(&mut self.lines, lines);
        let outer_pos = std::mem::replace(&mut self.pos, 0);
        let outer_fences = std::mem::take(&mut self.fences);
        let outer_splitting = std::mem::replace(&mut self.splitting, false);
        self.depth_base += outer_fences.len() + 1;

        let mut blocks = Vec::new();
        while self.pos < self.lines.len() {
            self.block(&mut blocks);
        }

        self.depth_base -= outer_fences.len() + 1;
        self.fences = outer_fences;
        self.splitting = outer_splitting;
        self.pos = outer_pos;
        self.lines = outer_lines;
        blocks
    }

    /// A run of items at one indent. Each item's *body* (the lines indented
    /// deeper than its marker) is read as blocks, so an item can hold more
    /// paragraphs, code, quotes, nested lists and so on.
    fn list(&mut self, indent: u32, ordered: bool) -> Block {
        let mut span = self.lines[self.pos].span;
        let mut items: Vec<ListItem> = Vec::new();

        while let Some(line) = self.peek() {
            // A blank line between items keeps the list together, if another
            // item of this list follows it.
            if line.kind == LineKind::Blank {
                match self.next_non_blank(self.pos) {
                    Some(next) if self.continues_list(self.lines[next], indent, ordered) => {
                        self.pos = next;
                        continue;
                    }
                    _ => break,
                }
            }
            let LineKind::ListItem {
                ordered: kind,
                text,
            } = line.kind
            else {
                break;
            };
            // A dedent, or a switch between bullets and numbers, ends it.
            if line.indent < indent || kind != ordered {
                break;
            }
            self.pos += 1;
            let mut item_span = line.span;
            // `- [ ]` and `- [x]` make a task item.
            let (checked, text) = self.task_marker(text);

            let body = self.item_body(line.indent);
            // Plain lines straight after the marker line continue its text.
            let mut text_span = text;
            let mut pieces = vec![text];
            let continuing = body
                .iter()
                .take_while(|l| matches!(l.kind, LineKind::Text | LineKind::ColumnBreak))
                .count();
            for next in &body[..continuing] {
                text_span = text_span.merge(next.span);
                pieces.push(next.span);
            }
            let mut children = vec![Block::Paragraph {
                inlines: self.inlines_of_lines(&pieces),
                span: text_span,
            }];
            // Everything else in the body is read as blocks.
            if let Some(last) = body.last() {
                item_span = item_span.merge(last.span);
            }
            let rest = body[continuing..].to_vec();
            if !rest.is_empty() {
                children.extend(self.item_blocks(rest));
            }
            span = span.merge(item_span);
            items.push(ListItem {
                checked,
                span: item_span,
                children,
            });
        }
        Block::List {
            ordered,
            items,
            span,
        }
    }

    /// Take the body of an item whose marker has indent `item_indent`: the
    /// lines after the marker line that are indented deeper (a nested list
    /// item needs 2 more), plus the blank lines between them. The lines are
    /// cut by the indentation of the first one and labelled again.
    fn item_body(&mut self, item_indent: u32) -> Vec<Line> {
        let belongs = |line: &Line| match line.kind {
            LineKind::ListItem { .. } => line.indent >= item_indent + 2,
            LineKind::Text => line.indent > item_indent,
            _ => false,
        };
        let start = self.pos;
        let mut end = start;
        let mut probe = start;
        while probe < self.lines.len() {
            let line = self.lines[probe];
            if line.kind == LineKind::Blank {
                // Blank lines belong only if a line of the body follows them.
                match self.next_non_blank(probe) {
                    Some(next) if belongs(&self.lines[next]) => {
                        probe = next;
                        continue;
                    }
                    _ => break,
                }
            }
            if !belongs(&line) {
                break;
            }
            probe += 1;
            end = probe;
        }
        self.pos = end;

        // Cut every line by the indentation of the first non-blank one.
        let Some(first) = self.lines[start..end]
            .iter()
            .find(|l| l.kind != LineKind::Blank)
            .map(|l| l.indent)
        else {
            return Vec::new();
        };
        self.lines[start..end]
            .iter()
            .map(|line| {
                let cut = if line.kind == LineKind::Blank {
                    0
                } else {
                    line.indent.min(first)
                };
                lex_line(
                    self.source,
                    (line.span.start + cut) as usize,
                    line.span.end as usize,
                )
            })
            .collect()
    }

    /// Read the lines of an item's body as blocks. Past the nesting limit
    /// the text is kept as one paragraph, so nothing is lost or leaks out.
    fn item_blocks(&mut self, lines: Vec<Line>) -> Vec<Block> {
        if self.depth_base + self.fences.len() >= MAX_DEPTH {
            let shown: Vec<Span> = lines
                .iter()
                .filter(|l| l.kind != LineKind::Blank)
                .map(|l| l.span)
                .collect();
            let span = shown.iter().fold(shown[0], |all, &s| all.merge(s));
            self.error(Code::DM012, "List items are nested too deeply", span);
            return vec![Block::Paragraph {
                inlines: self.inlines_of_lines(&shown),
                span,
            }];
        }
        self.parse_nested(lines)
    }

    /// Does `line` start another item of the list at `indent`?
    fn continues_list(&self, line: Line, indent: u32, ordered: bool) -> bool {
        matches!(line.kind, LineKind::ListItem { ordered: kind, .. } if kind == ordered)
            && line.indent >= indent
    }

    /// The index of the first line at or after `from` that is not blank.
    fn next_non_blank(&self, from: usize) -> Option<usize> {
        (from..self.lines.len()).find(|&i| self.lines[i].kind != LineKind::Blank)
    }

    /// Look for a task marker (`[ ]`, `[x]` or `[X]`, then a space or the end)
    /// at the start of an item's text. Returns the state and the rest of the text.
    fn task_marker(&self, text: Span) -> (Option<bool>, Span) {
        let raw = self.text(text).as_bytes();
        let checked = match raw {
            [b'[', b' ', b']', rest @ ..] if matches!(rest.first(), None | Some(b' ')) => false,
            [b'[', b'x' | b'X', b']', rest @ ..] if matches!(rest.first(), None | Some(b' ')) => {
                true
            }
            _ => return (None, text),
        };
        // Skip the marker and the one space after it, if there is one.
        let used = if raw.get(3) == Some(&b' ') { 4 } else { 3 };
        (Some(checked), Span::new(text.start + used, text.end))
    }

    /// A `:::type` block. `pos` is on the opening line.
    fn fenced(&mut self, open: Line, colons: u32, name: Span, attrs: Span, out: &mut Vec<Block>) {
        self.pos += 1;
        let name = self.text(name);
        // Raw blocks never recurse, so only containers are limited by depth.
        let container = !matches!(name, "code" | "math" | "table");
        if container && self.depth_base + self.fences.len() >= MAX_DEPTH {
            self.error(Code::DM012, "Blocks are nested too deeply", open.span);
            // Still read up to the matching closer, and keep the text as code,
            // so nothing leaks into the surrounding blocks.
            let (lines, span) = self.skip_nested(open, colons);
            out.push(Block::Code {
                lang: None,
                file: None,
                content: self.join(&lines),
                span,
            });
            return;
        }
        match name {
            "code" => {
                let mut attrs = self.attributes(attrs, &["lang", "file"]);
                let (lines, span) = self.raw_body(open, colons);
                out.push(Block::Code {
                    lang: attrs.remove("lang"),
                    file: attrs.remove("file"),
                    content: self.join(&lines),
                    span,
                });
            }
            "math" => {
                self.attributes(attrs, &[]);
                let (lines, span) = self.raw_body(open, colons);
                out.push(Block::Math {
                    content: self.join(&lines),
                    span,
                });
            }
            "table" => {
                self.attributes(attrs, &[]);
                let (lines, span) = self.raw_body(open, colons);
                let table = self.table(&lines, span);
                out.push(table);
            }
            "callout" => {
                let mut attrs = self.attributes(attrs, &["type", "title"]);
                let kind = match attrs.get("type").map(String::as_str) {
                    Some("info") => CalloutKind::Info,
                    Some("tip") => CalloutKind::Tip,
                    Some("warning") => CalloutKind::Warning,
                    Some("danger") => CalloutKind::Danger,
                    _ => {
                        let message = "Callout type must be info, tip, warning or danger";
                        self.error(Code::DM031, message, open.span);
                        CalloutKind::Info
                    }
                };
                let (mut parts, span) = self.container_body(open, colons, false);
                out.push(Block::Callout {
                    kind,
                    title: attrs.remove("title"),
                    children: parts.pop().unwrap_or_default(),
                    span,
                });
            }
            "columns" => {
                self.attributes(attrs, &[]);
                let (columns, span) = self.container_body(open, colons, true);
                out.push(Block::Columns { columns, span });
            }
            other => {
                let mut message = format!("Unknown block type `{other}`");
                if let Some(guess) = closest_block_type(other) {
                    message.push_str(&format!("; did you mean `{guess}`?"));
                }
                self.error(Code::DM002, message, open.span);
                // Keep the content: parse it as if the fences were not there.
                let (parts, _) = self.container_body(open, colons, false);
                out.extend(parts.into_iter().flatten());
            }
        }
    }

    /// Lines of a code, math or table block. Nothing inside is interpreted.
    fn raw_body(&mut self, open: Line, colons: u32) -> (Vec<Span>, Span) {
        let mut body = Vec::new();
        let mut span = open.span;
        while let Some(line) = self.peek() {
            if let LineKind::FenceClose { colons: found } = line.kind {
                if found == colons {
                    self.pos += 1;
                    return (body, span.merge(line.span));
                }
                // This closes an enclosing block, so our own closer is
                // missing. Leave the line for the parent to consume.
                if self.fences.contains(&found) {
                    break;
                }
            }
            self.pos += 1;
            span = span.merge(line.span);
            body.push(line.span);
        }
        self.error(Code::DM010, "Unclosed block", open.span);
        (body, span)
    }

    /// Read a block that is too deeply nested without recursing: lines up to
    /// its closer, counting inner fences with the same number of colons.
    fn skip_nested(&mut self, open: Line, colons: u32) -> (Vec<Span>, Span) {
        let mut body = Vec::new();
        let mut span = open.span;
        let mut depth = 1usize;
        while let Some(line) = self.peek() {
            match line.kind {
                LineKind::FenceClose { colons: found } if found == colons => {
                    depth -= 1;
                    if depth == 0 {
                        self.pos += 1;
                        return (body, span.merge(line.span));
                    }
                }
                // A closer of an enclosing block: ours is missing.
                LineKind::FenceClose { colons: found } if self.fences.contains(&found) => break,
                LineKind::FenceOpen { colons: found, .. } if found == colons => depth += 1,
                _ => {}
            }
            self.pos += 1;
            span = span.merge(line.span);
            body.push(line.span);
        }
        self.error(Code::DM010, "Unclosed block", open.span);
        (body, span)
    }

    fn join(&self, lines: &[Span]) -> String {
        let lines: Vec<&str> = lines.iter().map(|&s| self.text(s)).collect();
        lines.join("\n")
    }

    /// Blocks inside a callout or columns. With `split`, "+++" starts a
    /// new group; otherwise there is exactly one group.
    fn container_body(&mut self, open: Line, colons: u32, split: bool) -> (Vec<Vec<Block>>, Span) {
        self.fences.push(colons);
        // `+++` only splits when this is a columns block; restore on exit.
        let outer_splitting = std::mem::replace(&mut self.splitting, split);
        let mut parts = vec![Vec::new()];
        let mut span = open.span;
        let mut closed = false;

        while let Some(line) = self.peek() {
            if let LineKind::FenceClose { colons: found } = line.kind {
                if found == colons {
                    self.pos += 1;
                    span = span.merge(line.span);
                    closed = true;
                    break;
                }
                // It closes an outer block, so this one was never closed.
                if self.fences.contains(&found) {
                    break;
                }
            }
            if split && line.kind == LineKind::ColumnBreak {
                self.pos += 1;
                parts.push(Vec::new());
            } else if let Some(current) = parts.last_mut() {
                self.block(current);
            }
            span = span.merge(self.lines[self.pos - 1].span);
        }

        self.fences.pop();
        self.splitting = outer_splitting;
        if !closed {
            self.error(Code::DM010, "Unclosed block", open.span);
        }
        (parts, span)
    }

    /// Read `[key="value" ...]`, accepting only the keys in `allowed`.
    /// Values may contain `\"` and `\\`. Pairs must be separated by spaces.
    fn attributes(&mut self, span: Span, allowed: &[&str]) -> BTreeMap<String, String> {
        let mut found = BTreeMap::new();
        let raw = self.text(span);
        if raw.is_empty() {
            return found;
        }
        let Some(mut rest) = raw.strip_prefix('[').and_then(|r| r.strip_suffix(']')) else {
            self.error(Code::DM003, "Attributes must be inside [ ]", span);
            return found;
        };
        loop {
            rest = rest.trim_start_matches(' ');
            if rest.is_empty() {
                break;
            }
            // A key is letters, digits, "-" or "_", followed by `="`.
            let key_len = rest.find(|c: char| !is_key_char(c)).unwrap_or(rest.len());
            let key = &rest[..key_len];
            let value = rest[key_len..]
                .strip_prefix('=')
                .filter(|_| !key.is_empty())
                .and_then(read_quoted);
            let Some((value, tail)) = value else {
                self.error(Code::DM003, "Expected key=\"value\"", span);
                break;
            };
            if !allowed.contains(&key) {
                self.error(Code::DM003, format!("Unknown attribute `{key}`"), span);
            } else if found.insert(key.to_string(), value).is_some() {
                self.error(Code::DM003, format!("Repeated attribute `{key}`"), span);
            }
            if !tail.is_empty() && !tail.starts_with(' ') {
                self.error(Code::DM003, "Separate attributes with a space", span);
                break;
            }
            rest = tail;
        }
        found
    }

    /// Build a table; the first row is the header.
    fn table(&mut self, lines: &[Span], span: Span) -> Block {
        let blank = lines.iter().all(|&line| self.text(line).trim().is_empty());
        if blank {
            let message = "This table has no content";
            self.diagnostics
                .push(Diagnostic::warning(Code::DM050, message, span));
        }
        let mut headers: Option<Vec<Vec<Inline>>> = None;
        let mut alignments: Option<Vec<Alignment>> = None;
        let mut rows = Vec::new();
        for &line in lines {
            let raw = self.text(line);
            let text = raw.trim();
            if text.is_empty() {
                continue;
            }
            let lead = (raw.len() - raw.trim_start().len()) as u32;
            let Some(cells) = split_row(text, line.start + lead) else {
                self.error(Code::DM030, "A row must start and end with |", line);
                continue;
            };
            // A Markdown-style row such as |---|:---:| is accepted right after
            // the header. It is not shown; it sets the column alignment.
            let after_header = headers.as_ref().is_some_and(|h| h.len() == cells.len());
            if after_header && rows.is_empty() && cells.iter().all(|(c, _)| is_separator_cell(c)) {
                alignments = Some(cells.iter().map(|(c, _)| alignment_of(c)).collect());
                continue;
            }
            let cells: Vec<Vec<Inline>> = cells
                .iter()
                .map(|(text, map)| parse_inlines_at(text, map))
                .collect();
            match &headers {
                None => headers = Some(cells),
                Some(head) => {
                    if cells.len() != head.len() {
                        let message =
                            format!("Expected {} cells, found {}", head.len(), cells.len());
                        self.error(Code::DM030, message, line);
                    }
                    rows.push(cells);
                }
            }
        }
        // Every line was a bad row: the errors above explain why, and this
        // says what the author ends up with.
        if headers.is_none() && !blank {
            let message = "This table has no valid rows";
            self.diagnostics
                .push(Diagnostic::warning(Code::DM050, message, span));
        }
        let headers = headers.unwrap_or_default();
        Block::Table {
            alignments: alignments.unwrap_or_else(|| vec![Alignment::None; headers.len()]),
            headers,
            rows,
            span,
        }
    }

    /// The `@meta { ... }` header. `pos` is on the opening line.
    fn meta(&mut self, late: bool) -> MetaBlock {
        let open = self.lines[self.pos];
        self.pos += 1;
        let mut entries = BTreeMap::new();
        let mut span = open.span;

        while let Some(line) = self.peek() {
            // A heading or fence means the closing "}" was forgotten.
            if matches!(
                line.kind,
                LineKind::Heading { .. } | LineKind::FenceOpen { .. }
            ) {
                break;
            }
            let text = self.text(line.span).trim();
            // For a late `@meta`, stop before consuming blank or non- `key:`
            // lines so following paragraphs and lists are not swallowed.
            if late && text != "}" && (text.is_empty() || !text.contains(':')) {
                break;
            }
            self.pos += 1;
            span = span.merge(line.span);
            if text == "}" {
                return MetaBlock { entries, span };
            }
            if text.is_empty() {
                continue;
            }
            let entry = text.split_once(':').and_then(|(key, value)| {
                let key = key.trim();
                // Same rule as attribute keys: letters, digits, "-" and "_".
                if key.is_empty() || !key.chars().all(is_key_char) {
                    return None;
                }
                Some((key, meta_value(value.trim())?))
            });
            match entry {
                Some((key, value)) => {
                    if entries.insert(key.to_string(), value).is_some() {
                        self.error(Code::DM004, format!("Repeated key `{key}`"), line.span);
                    }
                }
                None => self.error(
                    Code::DM004,
                    "Invalid @meta line: expected `key: value`, with a key of letters, digits, - or _",
                    line.span,
                ),
            }
        }
        self.error(Code::DM010, "Unclosed @meta", open.span);
        MetaBlock { entries, span }
    }
}

/// Split `| a | b |` into cells. `\|` is a literal pipe. `base` is where the
/// row starts in the file. Each cell comes with a map back to the file, so
/// that nodes inside it get exact spans even after `\|` loses its backslash.
fn split_row(row: &str, base: u32) -> Option<Vec<(String, SourceMap)>> {
    let body = row.strip_prefix('|')?;
    let origin = base + 1; // the file position of `body[0]`
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut points = vec![(0, origin)];
    let mut chars = body.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        let here = origin + i as u32;
        match c {
            // `\|` is one pipe: the backslash is dropped, so from the pipe on
            // the text sits one byte further right in the file.
            '\\' if matches!(chars.peek(), Some(&(_, '|'))) => {
                chars.next();
                points.push((cell.len() as u32, here + 1));
                cell.push('|');
            }
            // Keep other escapes intact for the inline parser.
            '\\' => {
                cell.push(c);
                if let Some((_, escaped)) = chars.next() {
                    cell.push(escaped);
                }
            }
            '|' => {
                let finished = std::mem::take(&mut cell);
                let map =
                    SourceMap::from_points(std::mem::replace(&mut points, vec![(0, here + 1)]));
                cells.push(trim_cell(finished, &map));
            }
            _ => cell.push(c),
        }
    }
    // Text left over means the closing pipe is missing.
    (cell.is_empty() && !cells.is_empty()).then_some(cells)
}

/// Trim a cell, keeping its map in step with the text that was cut off.
fn trim_cell(cell: String, map: &SourceMap) -> (String, SourceMap) {
    let lead = cell.len() - cell.trim_start().len();
    (cell.trim().to_string(), map.skip(lead))
}

/// Read a string, number, boolean or list of strings.
fn meta_value(value: &str) -> Option<MetaValue> {
    match value {
        "true" => return Some(MetaValue::Bool(true)),
        "false" => return Some(MetaValue::Bool(false)),
        _ => {}
    }
    if value.starts_with('"') {
        let (text, rest) = read_quoted(value)?;
        return rest.is_empty().then_some(MetaValue::String(text));
    }
    if let Some(inner) = value.strip_prefix('[') {
        let mut rest = inner.strip_suffix(']')?.trim();
        let mut list = Vec::new();
        while !rest.is_empty() {
            let (text, tail) = read_quoted(rest)?;
            list.push(text);
            let tail = tail.trim_start();
            rest = match tail.strip_prefix(',') {
                Some(next) => next.trim_start(),
                None if tail.is_empty() => tail,
                None => return None,
            };
        }
        return Some(MetaValue::List(list));
    }
    // JSON has no infinity or NaN, so reject them.
    let number: f64 = value.parse().ok()?;
    number.is_finite().then_some(MetaValue::Number(number))
}

/// Read a quoted string such as `"abc" rest`: returns `abc` and ` rest`.
/// Inside the quotes, `\"` is a quote and `\\` is a backslash. Any other
/// backslash is kept as written.
fn read_quoted(input: &str) -> Option<(String, &str)> {
    let body = input.strip_prefix('"')?;
    let mut chars = body.char_indices();
    let mut value = String::new();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((value, &body[i + 1..])),
            '\\' => match chars.next()? {
                (_, escaped @ ('"' | '\\')) => value.push(escaped),
                (_, other) => {
                    value.push('\\');
                    value.push(other);
                }
            },
            _ => value.push(c),
        }
    }
    None
}

/// The block types DocMark knows.
const BLOCK_TYPES: [&str; 5] = ["code", "math", "callout", "table", "columns"];

/// The known block type closest to `name`, if it is close enough to be a
/// likely typo (`Code`, `colums`, `calout`, ...).
fn closest_block_type(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    BLOCK_TYPES
        .into_iter()
        .map(|known| (edit_distance(&name, known), known))
        .filter(|&(distance, _)| distance <= 2)
        .min_by_key(|&(distance, _)| distance)
        .map(|(_, known)| known)
}

/// Number of single-character edits needed to turn `a` into `b`.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    // `row[j]` is the distance between the part of `a` read so far and `b[..j]`.
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if ca == *cb {
                diagonal
            } else {
                1 + diagonal.min(above).min(row[j])
            };
            diagonal = above;
        }
    }
    row[b.len()]
}

/// Is this table cell like `---`, `:---` or `:---:`?
fn is_separator_cell(cell: &str) -> bool {
    let cell = cell.trim();
    let cell = cell.strip_prefix(':').unwrap_or(cell);
    let cell = cell.strip_suffix(':').unwrap_or(cell);
    !cell.is_empty() && cell.chars().all(|c| c == '-')
}

/// The alignment a separator cell asks for: `:---` left, `:---:` centre,
/// `---:` right, `---` none.
fn alignment_of(cell: &str) -> Alignment {
    let cell = cell.trim();
    match (cell.starts_with(':'), cell.ends_with(':')) {
        (true, true) => Alignment::Center,
        (true, false) => Alignment::Left,
        (false, true) => Alignment::Right,
        (false, false) => Alignment::None,
    }
}

/// Characters allowed in attribute and `@meta` keys.
fn is_key_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_source_len_accepts_limit() {
        assert!(check_source_len(0).is_ok());
        assert!(check_source_len(MAX_SOURCE_BYTES).is_ok());
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn check_source_len_rejects_above_limit() {
        let err = check_source_len(MAX_SOURCE_BYTES + 1).expect_err("should reject oversized len");
        assert_eq!(err.len, MAX_SOURCE_BYTES + 1);
        assert_eq!(err.limit, MAX_SOURCE_BYTES);
    }
}
