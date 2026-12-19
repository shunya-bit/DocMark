//! Inline parser: `**bold**`, `*italic*`, `` `code` ``, `[label](url)`,
//! `![alt](url)` and backslash escapes.
//!
//! It reads the text once, keeping a stack of markers that are still open.
//! A marker that never closes is plain text, so this can never fail.

use crate::ast::Inline;
use std::collections::HashMap;

/// Limit on open markers. It keeps the tree shallow and parsing fast.
const MAX_OPEN: usize = 16;
/// Longest link target. It stops hostile input from causing slow rescans.
const MAX_URL: usize = 2048;

#[derive(Clone, Copy, PartialEq)]
enum Marker {
    Root,
    Bold,
    Italic,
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
            Marker::Link => "[",
            Marker::Image => "![",
        }
    }
}

/// One open marker and what has been read inside it.
struct Frame {
    marker: Marker,
    out: Vec<Inline>,
}

/// Turn one piece of text into inline nodes.
pub fn parse_inlines(text: &str) -> Vec<Inline> {
    // The first frame is the result itself and is never removed.
    let mut stack = vec![Frame {
        marker: Marker::Root,
        out: Vec::new(),
    }];
    let mut pos = 0;
    // Where the backtick runs are, found once and only if needed.
    let mut runs: Option<HashMap<usize, Vec<usize>>> = None;

    while let Some(c) = text[pos..].chars().next() {
        let rest = &text[pos..];
        match c {
            '\\' => match rest[1..].chars().next() {
                // A backslash makes the next punctuation mark ordinary.
                Some(next) if next.is_ascii_punctuation() => {
                    push_text(&mut stack, &rest[1..2]);
                    pos += 2;
                }
                _ => {
                    push_text(&mut stack, "\\");
                    pos += 1;
                }
            },
            // Code wins over everything: nothing inside it is formatted.
            // A run of N backticks is closed by the next run of exactly N,
            // so ``a`b`` can contain a single backtick.
            '`' => {
                let run = rest.bytes().take_while(|&b| b == b'`').count();
                let runs = runs.get_or_insert_with(|| backtick_runs(text));
                match closing_run(runs, pos + run, run) {
                    Some(close) => {
                        push(
                            &mut stack,
                            Inline::Code(code_content(&text[pos + run..close])),
                        );
                        pos = close + run;
                    }
                    None => {
                        // No partner: the whole run is plain text.
                        push_text(&mut stack, &rest[..run]);
                        pos += run;
                    }
                }
            }
            '*' => pos += star(&mut stack, text, pos),
            '[' => {
                open(&mut stack, Marker::Link);
                pos += 1;
            }
            '!' if rest.starts_with("![") => {
                open(&mut stack, Marker::Image);
                pos += 2;
            }
            ']' => pos += close_link(&mut stack, rest),
            _ => {
                push_text(&mut stack, &rest[..c.len_utf8()]);
                pos += c.len_utf8();
            }
        }
    }

    // Whatever is still open was never closed.
    while stack.len() > 1 {
        let top = stack.len() - 1;
        flatten(&mut stack, top);
    }
    stack.pop().map(|f| f.out).unwrap_or_default()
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

/// Handle `*` or `**`. Returns the number of bytes used.
fn star(stack: &mut Vec<Frame>, text: &str, pos: usize) -> usize {
    let rest = &text[pos..];
    // A closer must touch the text before it; an opener the text after it.
    let after_text = text[..pos]
        .chars()
        .next_back()
        .is_some_and(|c| !c.is_whitespace());
    let mut marker = if rest.starts_with("**") {
        Marker::Bold
    } else {
        Marker::Italic
    };
    // In "***", close the inner italic before the outer bold.
    let italic_on_top = stack.last().is_some_and(|f| f.marker == Marker::Italic);
    if after_text && italic_on_top && rest.starts_with("***") {
        marker = Marker::Italic;
    }
    let len = marker.literal().len();
    let before_text = rest[len..]
        .chars()
        .next()
        .is_some_and(|c| !c.is_whitespace());

    if after_text {
        let found = stack.iter().rposition(|f| f.marker == marker);
        // Empty pairs like "****" stay as text.
        if let Some(i) = found.filter(|&i| i + 1 < stack.len() || !stack[i].out.is_empty()) {
            while stack.len() > i + 1 {
                flatten(stack, stack.len() - 1);
            }
            if let Some(frame) = stack.pop() {
                let node = if marker == Marker::Bold {
                    Inline::Bold(frame.out)
                } else {
                    Inline::Italic(frame.out)
                };
                push(stack, node);
            }
            return len;
        }
    }
    if before_text {
        open(stack, marker);
    } else {
        push_text(stack, marker.literal());
    }
    len
}

/// Handle `]`, which may finish a link or an image.
/// Returns the number of bytes used.
fn close_link(stack: &mut Vec<Frame>, rest: &str) -> usize {
    let opener = |f: &Frame| matches!(f.marker, Marker::Link | Marker::Image);
    let Some(mut i) = stack.iter().rposition(opener) else {
        push_text(stack, "]");
        return 1;
    };
    while stack.len() > i + 1 {
        flatten(stack, stack.len() - 1);
    }
    let Some((url, used)) = link_target(&rest[1..]) else {
        // Just brackets, not a link.
        flatten(stack, i);
        push_text(stack, "]");
        return 1;
    };
    let is_image = stack[i].marker == Marker::Image;
    // Links cannot contain links, so outer "[" markers become text.
    // (An image may sit inside a link: `[![logo](a.png)](home)`.)
    if !is_image {
        while let Some(outer) = stack[..i].iter().rposition(|f| f.marker == Marker::Link) {
            flatten(stack, outer);
            i -= 1;
        }
    }
    if let Some(frame) = stack.pop() {
        let node = if is_image {
            Inline::Image {
                alt: plain_text(&frame.out),
                url,
            }
        } else {
            Inline::Link {
                label: frame.out,
                url,
            }
        };
        push(stack, node);
    }
    1 + used
}

/// The text of some inlines with all formatting removed (for image `alt`).
fn plain_text(items: &[Inline]) -> String {
    let mut text = String::new();
    for item in items {
        match item {
            Inline::Text(t) | Inline::Code(t) => text.push_str(t),
            Inline::Bold(inner) | Inline::Italic(inner) => text.push_str(&plain_text(inner)),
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

/// Start a new frame, or keep the marker as text if too many are open.
fn open(stack: &mut Vec<Frame>, marker: Marker) {
    if stack.len() > MAX_OPEN {
        push_text(stack, marker.literal());
    } else {
        stack.push(Frame {
            marker,
            out: Vec::new(),
        });
    }
}

/// Give up on the frame at `i`: its marker becomes ordinary text.
fn flatten(stack: &mut Vec<Frame>, i: usize) {
    let frame = stack.remove(i);
    let target = &mut stack[i - 1].out;
    append_text(target, frame.marker.literal());
    for node in frame.out {
        match node {
            Inline::Text(text) => append_text(target, &text),
            other => target.push(other),
        }
    }
}

/// Add a node to the innermost frame.
fn push(stack: &mut [Frame], node: Inline) {
    if let Some(frame) = stack.last_mut() {
        frame.out.push(node);
    }
}

/// Add text to the innermost frame.
fn push_text(stack: &mut [Frame], text: &str) {
    if let Some(frame) = stack.last_mut() {
        append_text(&mut frame.out, text);
    }
}

/// Join neighbouring text, so "a" + "b" is one node.
fn append_text(out: &mut Vec<Inline>, text: &str) {
    match out.last_mut() {
        Some(Inline::Text(last)) => last.push_str(text),
        _ if !text.is_empty() => out.push(Inline::Text(text.to_string())),
        _ => {}
    }
}
