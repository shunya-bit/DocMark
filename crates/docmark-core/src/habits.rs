//! Markdown habits: text that is valid DocMark, but was almost certainly
//! written as Markdown and so does not show what the author expects.
//!
//! Markdown never reports mistakes, so people paste Markdown into a `.dmk`
//! file and get odd output with no warning at all. This stage looks for the
//! most common cases and reports them as warnings (`DM060`).
//!
//! It aims for **precision**: a warning should almost never be wrong, even if
//! that means missing some cases. Raw blocks (`:::code`, `:::math`,
//! `:::table`) and code spans are never inspected, so a document can still
//! show Markdown as an example.

use crate::ast::{Block, Document, Inline};
use crate::diagnostic::{Code, Diagnostic};
use crate::span::Span;

/// Look for Markdown habits in a parsed document. `source` must be the text
/// the document was parsed from.
pub fn find_markdown_habits(source: &str, doc: &Document) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    front_matter(source, doc, &mut found);
    visit(source, &doc.blocks, true, &mut found);
    found
}

fn warn(found: &mut Vec<Diagnostic>, message: String, start: u32, end: u32) {
    found.push(Diagnostic::warning(
        Code::DM060,
        message,
        Span::new(start, end),
    ));
}

/// Walk the blocks that hold ordinary text, including nested ones.
fn visit(source: &str, blocks: &[Block], top_level: bool, found: &mut Vec<Diagnostic>) {
    for block in blocks {
        match block {
            Block::Paragraph { span, inlines } => {
                paragraph_lines(source, *span, top_level, found);
                text_habits(source, inlines, found);
            }
            Block::Heading { inlines, .. } => text_habits(source, inlines, found),
            Block::Table { headers, rows, .. } => {
                for cell in headers.iter().chain(rows.iter().flatten()) {
                    text_habits(source, cell, found);
                }
            }
            Block::Callout { children, .. } | Block::Quote { children, .. } => {
                visit(source, children, false, found);
            }
            Block::Columns { columns, .. } => {
                for column in columns {
                    visit(source, column, false, found);
                }
            }
            Block::List { items, .. } => {
                for item in items {
                    visit(source, &item.children, false, found);
                }
            }
            Block::Code { .. } | Block::Math { .. } | Block::Rule { .. } => {}
        }
    }
}

// ---------------------------------------------------------------------
// Whole lines: code fences, table separators, heading underlines,
// backslash line breaks, reference links, and indented code blocks
// ---------------------------------------------------------------------

/// Check each source line of a paragraph. Each habit is reported once per
/// paragraph, at the first line where it appears.
fn paragraph_lines(source: &str, span: Span, top_level: bool, found: &mut Vec<Diagnostic>) {
    let text = &source[span.start as usize..span.end as usize];
    let (
        mut fence_seen,
        mut table_seen,
        mut setext_seen,
        mut br_seen,
        mut refdef_seen,
        mut indent_seen,
    ) = (false, false, false, false, false, false);

    let lines: Vec<&str> = text.split('\n').collect();
    let mut offset = span.start;
    for (i, raw) in lines.iter().enumerate() {
        // Lines inside a quote still carry their `>` markers in the source.
        let (skipped, line) = strip_quote_markers(raw);
        let trimmed_end = line.trim_end_matches('\r');
        let trimmed = trimmed_end.trim();
        let lead = trimmed_end.len() - trimmed_end.trim_start().len();
        let start = offset + (skipped + lead) as u32;
        let end = start + trimmed.len() as u32;

        if !fence_seen && is_code_fence(trimmed) {
            fence_seen = true;
            warn(
                found,
                "Markdown code fence: write :::code [lang=\"...\"] ... ::: instead".into(),
                start,
                end,
            );
        }
        if !table_seen && is_table_separator(trimmed) {
            table_seen = true;
            warn(
                found,
                "Markdown table row: wrap the table in :::table ... ::: instead".into(),
                start,
                end,
            );
        }
        if !setext_seen && i > 0 && is_setext_h1_underline(trimmed) {
            let (_, prev) = strip_quote_markers(lines[i - 1]);
            if !prev.trim().is_empty() {
                setext_seen = true;
                warn(
                    found,
                    "Markdown heading underline: write `# Heading` instead".into(),
                    start,
                    end,
                );
            }
        }
        if !br_seen && i + 1 < lines.len() && is_trailing_backslash(trimmed_end) {
            br_seen = true;
            let bs_start = offset + (skipped + trimmed_end.len() - 1) as u32;
            warn(
                found,
                "Markdown backslash line break is literal `\\` in DocMark".into(),
                bs_start,
                bs_start + 1,
            );
        }
        if !refdef_seen && is_ref_link_def(trimmed) {
            refdef_seen = true;
            warn(
                found,
                "Markdown reference-style link: write `[label](url)` inline instead".into(),
                start,
                end,
            );
        }
        if !indent_seen
            && top_level
            && skipped == 0
            && lead >= 4
            && !trimmed.is_empty()
            && !is_code_fence(trimmed)
        {
            indent_seen = true;
            warn(
                found,
                "Indented block (4+ spaces): if this is code, wrap it in :::code ... :::".into(),
                offset,
                end,
            );
        }
        offset += raw.len() as u32 + 1;
    }
}

/// Remove leading `>` markers (and the spaces around them) from a line that
/// sits inside a quote. Returns how many bytes were removed, and the rest.
fn strip_quote_markers(line: &str) -> (usize, &str) {
    let mut rest = line.trim_start();
    if !rest.starts_with('>') {
        return (0, line);
    }
    while let Some(after) = rest.strip_prefix('>') {
        rest = after.trim_start();
    }
    (line.len() - rest.len(), rest)
}

/// ```` ``` ````, ```` ```rust ````, `~~~` or `~~~python` and nothing else.
/// (A line like ```` ```code``` ```` is a one-line code span, not a fence.)
fn is_code_fence(line: &str) -> bool {
    for marker in ['`', '~'] {
        let run = line.chars().take_while(|&c| c == marker).count();
        if run >= 3 {
            let info = &line[run..];
            return info
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '+' | '#' | '.' | '-'));
        }
    }
    false
}

/// A Markdown table separator such as `|---|---|`, `| :--- | ---: |` or
/// `---|---`: pipes, dashes, colons and spaces only, with every cell a run
/// of dashes optionally capped by colons.
fn is_table_separator(line: &str) -> bool {
    if !line.contains('|') || !line.contains('-') {
        return false;
    }
    let mut cells = line.split('|').map(str::trim).filter(|c| !c.is_empty());
    let mut any = false;
    cells.all(|cell| {
        any = true;
        let cell = cell.strip_prefix(':').unwrap_or(cell);
        let cell = cell.strip_suffix(':').unwrap_or(cell);
        !cell.is_empty() && cell.chars().all(|c| c == '-')
    }) && any
}

/// Three or more `=` and nothing else, directly under a non-blank text line.
fn is_setext_h1_underline(line: &str) -> bool {
    line.len() >= 3 && line.bytes().all(|b| b == b'=')
}

/// An unescaped trailing `\` at the end of a non-last paragraph line.
fn is_trailing_backslash(line: &str) -> bool {
    if !line.ends_with('\\') {
        return false;
    }
    let backslashes = line.bytes().rev().take_while(|&b| b == b'\\').count();
    backslashes % 2 == 1
}

/// `[label]: https://...`, `[label]: http://...`, `[label]: mailto:...`,
/// `[label]: /path`, `[label]: #anchor`, or `[label]: docs/page.html`.
fn is_ref_link_def(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('[') else {
        return false;
    };
    let Some((label, after)) = rest.split_once("]:") else {
        return false;
    };
    if label.trim().is_empty() || label.contains('[') || label.contains(']') {
        return false;
    }
    let target = after.trim_start();
    let first = target.split_whitespace().next().unwrap_or("");
    !first.is_empty()
        && (first.starts_with("http://")
            || first.starts_with("https://")
            || first.starts_with("mailto:")
            || first.starts_with('/')
            || first.starts_with('#')
            || first.contains('/'))
}

// ---------------------------------------------------------------------
// YAML front matter
// ---------------------------------------------------------------------

/// `---`, some `key: value` lines (and perhaps YAML lists), then `---`, at
/// the very top of the file. DocMark reads that as a rule, some paragraphs
/// and lists, and another rule.
fn front_matter(source: &str, doc: &Document, found: &mut Vec<Diagnostic>) {
    let blocks = doc.blocks.as_slice();
    let Some(Block::Rule { span: open }) = blocks.first() else {
        return;
    };
    // Nothing but blank lines (and an invisible BOM) may come before it.
    let before = source[..open.start as usize].trim_start_matches('\u{feff}');
    if !before.trim().is_empty() {
        return;
    }
    // The closing rule, and what sits between the two.
    let Some(close) = blocks[1..]
        .iter()
        .position(|block| matches!(block, Block::Rule { .. }))
    else {
        return;
    };
    let between = &blocks[1..=close];
    let text_of = |span: &Span| &source[span.start as usize..span.end as usize];
    // The first thing must be a paragraph that starts with a `key:` line.
    let Some(Block::Paragraph { span: first, .. }) = between.first() else {
        return;
    };
    if !text_of(first).lines().next().is_some_and(is_yaml_key_line) {
        return;
    }
    // Everything between must look like YAML: key lines, or lists.
    let looks_like_yaml = between.iter().all(|block| match block {
        Block::Paragraph { span, .. } => text_of(span).lines().all(is_yaml_line),
        Block::List { .. } | Block::Rule { .. } => true,
        _ => false,
    });
    if looks_like_yaml {
        warn(
            found,
            "YAML front matter: use @meta { key: \"value\" } at the top instead".into(),
            open.start,
            open.end,
        );
    }
}

/// `key: value` or `key:` with a simple key.
fn is_yaml_key_line(line: &str) -> bool {
    let Some((key, rest)) = line.trim_end().split_once(':') else {
        return false;
    };
    !key.is_empty()
        && key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && (rest.is_empty() || rest.starts_with(' '))
}

/// A line that can appear in simple YAML: a key line, or an indented or
/// list continuation line.
fn is_yaml_line(line: &str) -> bool {
    line.starts_with(' ') || line.starts_with("- ") || is_yaml_key_line(line)
}

// ---------------------------------------------------------------------
// _italic_ and __bold__
// ---------------------------------------------------------------------

/// Look in the plain text of inline nodes (never in code) for `_text_` /
/// `__text__`, Markdown `<autolinks>`, raw HTML tags, and link/image titles.
fn text_habits(source: &str, inlines: &[Inline], found: &mut Vec<Diagnostic>) {
    for inline in inlines {
        match inline {
            Inline::Text { span, .. } => {
                let raw = &source[span.start as usize..span.end as usize];
                for (s, e, run) in underscore_emphasis(raw) {
                    let shown: String = raw[s..e].chars().take(30).collect();
                    let advice = if run == 1 {
                        "*text* for italic"
                    } else {
                        "**text** for bold"
                    };
                    let message = format!("`{shown}` is plain text in DocMark: use {advice}");
                    warn(found, message, span.start + s as u32, span.start + e as u32);
                }
                for (s, e, msg) in angle_bracket_habits(raw) {
                    warn(found, msg, span.start + s as u32, span.start + e as u32);
                }
                for (s, e, msg) in link_title_habits(raw) {
                    warn(found, msg, span.start + s as u32, span.start + e as u32);
                }
            }
            Inline::Bold { children, .. }
            | Inline::Italic { children, .. }
            | Inline::Strike { children, .. } => text_habits(source, children, found),
            Inline::Link { label, .. } => text_habits(source, label, found),
            Inline::Code { .. } | Inline::Image { .. } => {}
        }
    }
}

/// Linear scan for Markdown link/image titles in plain text.
/// DocMark's inline parser rejects whitespace inside `(...)`, so these never
/// become `Inline::Link` or `Inline::Image` nodes.
fn link_title_habits(raw: &str) -> Vec<(usize, usize, String)> {
    let bytes = raw.as_bytes();
    let mut found = Vec::new();
    let mut pos = 0;
    let mut scan = 0;
    let mut last_open: Option<usize> = None;

    while let Some(rel) = raw[pos..].find("](") {
        let close_bracket = pos + rel;
        let open_paren = close_bracket + 1;
        // Advance last_open forward once per byte instead of rfinding backwards.
        while scan < close_bracket {
            match bytes[scan] {
                b'\n' => last_open = None,
                b'[' => last_open = Some(scan),
                _ => {}
            }
            scan += 1;
        }
        let Some(open_bracket) = last_open else {
            pos = open_paren + 1;
            continue;
        };
        if open_bracket > 0 && bytes[open_bracket - 1] == b'\\' {
            pos = open_paren + 1;
            continue;
        }
        let Some(close_rel) = raw[open_paren + 1..].find([')', '\n']) else {
            break;
        };
        let close_paren = open_paren + 1 + close_rel;
        if bytes[close_paren] != b')' {
            pos = close_paren + 1;
            continue;
        }
        let inner = &raw[open_paren + 1..close_paren];
        if has_markdown_link_title(inner) {
            let is_image = open_bracket > 0 && bytes[open_bracket - 1] == b'!';
            let start = if is_image {
                open_bracket - 1
            } else {
                open_bracket
            };
            let message = if is_image {
                "Markdown image title is plain text in DocMark: use image syntax without a title"
            } else {
                "Markdown link title is plain text in DocMark: use `[label](url)`"
            };
            found.push((start, close_paren + 1, message.into()));
            last_open = None;
        }
        pos = close_paren + 1;
    }
    found
}

/// True when a link/image target looks like `url "title"` or `url 'title'`.
fn has_markdown_link_title(url: &str) -> bool {
    let trimmed = url.trim();
    let Some((target, rest)) = trimmed.split_once(char::is_whitespace) else {
        return false;
    };
    if target.is_empty() {
        return false;
    }
    let title = rest.trim_start();
    (title.starts_with('"') && title.ends_with('"') && title.len() >= 2)
        || (title.starts_with('\'') && title.ends_with('\'') && title.len() >= 2)
}

/// Common HTML tag names (lowercase) used to distinguish raw HTML from prose
/// or Rust generics like `Vec<String>`.
const HTML_TAGS: &[&str] = &[
    "a",
    "abbr",
    "article",
    "aside",
    "b",
    "blockquote",
    "body",
    "br",
    "button",
    "code",
    "details",
    "div",
    "em",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "i",
    "iframe",
    "img",
    "input",
    "label",
    "li",
    "link",
    "main",
    "meta",
    "nav",
    "ol",
    "p",
    "pre",
    "script",
    "section",
    "small",
    "span",
    "strong",
    "style",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "tr",
    "u",
    "ul",
];

/// Linear scan for `<autolinks>` and raw HTML tags/comments inside raw text.
fn angle_bracket_habits(raw: &str) -> Vec<(usize, usize, String)> {
    let bytes = raw.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    let mut next_stop: Option<usize> = None;
    let mut comment_end_missing = false;

    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        // HTML comment: <!-- ... -->
        if raw[i..].starts_with("<!--") {
            if !comment_end_missing {
                if let Some(end_rel) = raw[i + 4..].find("-->") {
                    let end = i + 4 + end_rel + 3;
                    found.push((
                        i,
                        end,
                        "Raw HTML comment is escaped as plain text in DocMark".into(),
                    ));
                    i = end;
                    continue;
                }
                comment_end_missing = true;
            }
            i += 4;
            continue;
        }
        // Cache the next `>` or `\n` so repeated `<` never rescans the tail.
        let stop = match next_stop {
            Some(pos) if pos > i => Some(pos),
            _ => {
                let found_stop = raw[i + 1..].find(['>', '\n']).map(|rel| i + 1 + rel);
                next_stop = found_stop;
                found_stop
            }
        };
        let Some(stop) = stop else {
            break;
        };
        if bytes[stop] != b'>' {
            i = stop + 1;
            continue;
        }
        let end = stop + 1;
        let inner = &raw[i + 1..stop];
        if is_autolink(inner) {
            found.push((
                i,
                end,
                "Markdown autolink: write `[label](url)` instead".into(),
            ));
            i = end;
            continue;
        }
        if is_raw_html_tag(inner) {
            let shown: String = raw[i..end].chars().take(30).collect();
            found.push((
                i,
                end,
                format!("Raw HTML `{shown}` is escaped as plain text in DocMark"),
            ));
            i = end;
            continue;
        }
        i += 1;
    }
    found
}

/// `https://...`, `http://...`, or `user@domain.tld` with no spaces.
fn is_autolink(inner: &str) -> bool {
    if inner.is_empty() || inner.len() > 256 || inner.starts_with('<') {
        return false;
    }
    if !(inner.starts_with("https://")
        || inner.starts_with("http://")
        || inner.starts_with("mailto:")
        || inner
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric))
    {
        return false;
    }
    if inner.bytes().any(|b| b.is_ascii_whitespace()) {
        return false;
    }
    if inner.starts_with("https://") || inner.starts_with("http://") || inner.starts_with("mailto:")
    {
        return inner.len() > 8;
    }
    if let Some((local, domain)) = inner.split_once('@') {
        return !local.is_empty()
            && !domain.is_empty()
            && !domain.contains('@')
            && domain.contains('.');
    }
    false
}

/// Closing (`/`), self-closing, or opening tag with a known HTML tag name
/// (matched case-insensitively). Requires attributes after whitespace to
/// contain `=` or end with `/` so prose like `a <b and c> d` is ignored.
fn is_raw_html_tag(inner: &str) -> bool {
    if inner.is_empty() || inner.len() > 1024 {
        return false;
    }
    let first = inner.as_bytes()[0];
    if !first.is_ascii_alphabetic() && first != b'/' {
        return false;
    }
    let rest = inner.strip_prefix('/').unwrap_or(inner);
    let self_closing = rest.trim_end().ends_with('/');
    let rest = rest.strip_suffix('/').unwrap_or(rest).trim_end();
    if rest.is_empty() {
        return false;
    }
    let name_end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
    let name = &rest[..name_end];
    if !HTML_TAGS.contains(&name.to_ascii_lowercase().as_str()) {
        return false;
    }
    let after_name = &rest[name_end..];
    after_name.is_empty() || self_closing || after_name.contains('=')
}

/// Find `_text_` and `__text__` in a piece of source text. Returns
/// `(start, end, underscores)` for each, with `end` after the closing
/// underscores. An opening mark must follow a space or an opening bracket
/// or quote, so `snake_case_names` and `a_b_c` are never matched, and an
/// escaped underscore (`\_`) is skipped.
fn underscore_emphasis(raw: &str) -> Vec<(usize, usize, usize)> {
    let bytes = raw.as_bytes();
    let mut found = Vec::new();
    // Once a search for a closing mark of length N fails on a line, later
    // marks on that line cannot succeed either: this keeps the scan linear.
    let mut no_close = [false; 3];
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'\n' => {
                no_close = [false; 3];
                i += 1;
            }
            b'_' => {
                let start = i;
                while i < bytes.len() && bytes[i] == b'_' {
                    i += 1;
                }
                let run = i - start;
                let opens = (run == 1 || run == 2)
                    && is_opening_boundary(raw[..start].chars().next_back())
                    && raw[i..].chars().next().is_some_and(|c| !c.is_whitespace());
                if opens && !no_close[run] {
                    match closing_underscores(raw, i, run) {
                        Some(close) => {
                            found.push((start, close + run, run));
                            i = close + run;
                        }
                        None => no_close[run] = true,
                    }
                }
            }
            _ => i += 1,
        }
    }
    found
}

/// May an opening mark come right after this character (or the start)?
fn is_opening_boundary(before: Option<char>) -> bool {
    match before {
        None => true,
        Some(c) => c.is_whitespace() || matches!(c, '(' | '[' | '{' | '"' | '\'' | '*'),
    }
}

/// May a closing mark come right before this character (or the end)?
fn is_closing_boundary(after: Option<char>) -> bool {
    match after {
        None => true,
        Some(c) => {
            c.is_whitespace()
                || matches!(
                    c,
                    ')' | ']' | '}' | '"' | '\'' | '.' | ',' | ';' | ':' | '!' | '?' | '*'
                )
        }
    }
}

/// The start of the closing mark for an opener of `run` underscores whose
/// content begins at `from`, on the same line.
fn closing_underscores(raw: &str, from: usize, run: usize) -> Option<usize> {
    let bytes = raw.as_bytes();
    let mut j = from;
    while j < bytes.len() {
        match bytes[j] {
            b'\n' => return None,
            b'\\' => j += 2,
            b'_' => {
                let start = j;
                while j < bytes.len() && bytes[j] == b'_' {
                    j += 1;
                }
                let touches_text = raw[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|c| !c.is_whitespace());
                if j - start == run && touches_text && is_closing_boundary(raw[j..].chars().next())
                {
                    return Some(start);
                }
            }
            _ => j += 1,
        }
    }
    None
}
