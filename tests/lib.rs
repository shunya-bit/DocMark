//! Shared helpers for the test suite in `suite/`.
//! A test file pulls them in with `use docmark_tests::*;`.

use docmark_core::{Block, Diagnostic, Document, Inline, Span};
use std::fs;
use std::path::PathBuf;

/// Small deterministic random generator (xorshift64). The same seed always
/// gives the same sequence, so any failure can be replayed.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[(self.next_u64() % items.len() as u64) as usize]
    }
}

/// Fragments that exercise every special case in the lexer, the parsers
/// and the renderer, including hostile HTML and links.
pub const PIECES: &[&str] = &[
    "# ",
    "## ",
    "###### ",
    "####### ",
    " {#",
    "{#id}",
    "{#}",
    "}",
    ":::",
    "::::",
    ":::::",
    "code",
    "math",
    "callout",
    "table",
    "columns",
    "nope",
    " [type=\"tip\"]",
    "[lang=\"x\"]",
    "[",
    "]",
    "\"",
    "\\",
    "=",
    "\n",
    "\n",
    "\n",
    "\r\n",
    "\n\n",
    "- ",
    "* ",
    "1. ",
    "12. ",
    "  ",
    "    ",
    "\t",
    "+++",
    "|",
    "| a | b |",
    "\\|",
    "**",
    "*",
    "***",
    "`",
    "](",
    ")",
    "(",
    "@meta {",
    "title: \"t\"",
    "tags: [\"a\", \"b\"]",
    "n: 1.5",
    "é",
    "漢",
    "😀",
    "\u{feff}",
    "\u{0}",
    "x",
    " ",
    "word",
    "<script>",
    "</script>",
    "<img src=x onerror=alert(1)>",
    "javascript:alert(1)",
    "[a](javascript:alert(1))",
    "[a](https://ok.example)",
    "&amp;",
    "\"><b>",
    "' onmouseover='x",
    "> ",
    " > ",
    "> > ",
    ">",
    "![",
    "![a](",
    "![a](x.png)",
    "![a](javascript:x)",
    "![x](//evil.com/a.png)",
    "|:---|---:|",
    "|---|",
    "  continued",
    "+++",
    "``",
    "`` a`b ``",
    "//evil.com",
    "\\\\host",
    ":::callout [type=\"tip\"]\n",
    ":::code\n",
    ":::columns\n",
    "```",
    "```rust",
    "~~~",
    "_a_",
    "__b__",
    " _c",
    "d_ ",
    "|---|---|",
    "---\nkey: v\n---\n",
    "> ```",
    "\\_",
    "- a\n  :::code\n  x\n  :::\n",
    "  > q\n",
    "\n  para\n",
    "1. ",
    "  - ",
    "- [x] ",
    "  # h\n",
    "  ---\n",
    "   :::callout [type=\"tip\"]\n",
];

/// A random document built from [`PIECES`].
pub fn random_source(rng: &mut Rng) -> String {
    let count = 1 + rng.next_u64() % 60;
    (0..count).map(|_| rng.pick(PIECES)).collect()
}

/// Collect every span in a block tree, including nested blocks, list items
/// and every inline node.
fn block_spans(blocks: &[Block], out: &mut Vec<Span>) {
    for block in blocks {
        match block {
            Block::Heading { span, inlines, .. } | Block::Paragraph { span, inlines } => {
                out.push(*span);
                inline_spans(inlines, out);
            }
            Block::Code { span, .. } | Block::Math { span, .. } | Block::Rule { span } => {
                out.push(*span);
            }
            Block::Table {
                span,
                headers,
                rows,
                ..
            } => {
                out.push(*span);
                for cell in headers.iter().chain(rows.iter().flatten()) {
                    inline_spans(cell, out);
                }
            }
            Block::Callout { span, children, .. } | Block::Quote { span, children } => {
                out.push(*span);
                block_spans(children, out);
            }
            Block::Columns { span, columns } => {
                out.push(*span);
                for column in columns {
                    block_spans(column, out);
                }
            }
            Block::List { span, items, .. } => {
                out.push(*span);
                for item in items {
                    out.push(item.span);
                    block_spans(&item.children, out);
                }
            }
        }
    }
}

/// Collect the span of every inline node, including nested ones.
fn inline_spans(inlines: &[Inline], out: &mut Vec<Span>) {
    for inline in inlines {
        out.push(inline.span());
        match inline {
            Inline::Bold { children, .. }
            | Inline::Italic { children, .. }
            | Inline::Strike { children, .. } => inline_spans(children, out),
            Inline::Link { label, .. } => inline_spans(label, out),
            Inline::Text { .. } | Inline::Code { .. } | Inline::Image { .. } => {}
        }
    }
}

/// Every inline node in a block tree, including nested blocks and list items.
fn collect_inlines<'a>(blocks: &'a [Block], out: &mut Vec<&'a Inline>) {
    fn nested<'a>(inlines: &'a [Inline], out: &mut Vec<&'a Inline>) {
        for inline in inlines {
            out.push(inline);
            match inline {
                Inline::Bold { children, .. }
                | Inline::Italic { children, .. }
                | Inline::Strike { children, .. } => nested(children, out),
                Inline::Link { label, .. } => nested(label, out),
                _ => {}
            }
        }
    }
    for block in blocks {
        match block {
            Block::Heading { inlines, .. } | Block::Paragraph { inlines, .. } => {
                nested(inlines, out);
            }
            Block::Table { headers, rows, .. } => {
                for cell in headers.iter().chain(rows.iter().flatten()) {
                    nested(cell, out);
                }
            }
            Block::Callout { children, .. } | Block::Quote { children, .. } => {
                collect_inlines(children, out);
            }
            Block::Columns { columns, .. } => {
                for column in columns {
                    collect_inlines(column, out);
                }
            }
            Block::List { items, .. } => {
                for item in items {
                    collect_inlines(&item.children, out);
                }
            }
            Block::Code { .. } | Block::Math { .. } | Block::Rule { .. } => {}
        }
    }
}

/// Check that the source text under every inline node looks like what the
/// node is: a link starts with `[` and ends with `)`, bold with `**`, and so
/// on. This catches any mistake in mapping positions back to the file.
pub fn check_inline_markers(source: &str, doc: &Document) -> Result<(), String> {
    let mut inlines = Vec::new();
    collect_inlines(&doc.blocks, &mut inlines);
    for inline in inlines {
        let span = inline.span();
        let Some(under) = source.get(span.start as usize..span.end as usize) else {
            return Err(format!("span {span:?} is not valid text"));
        };
        let (start, end) = match inline {
            Inline::Code { .. } => ("`", "`"),
            Inline::Bold { .. } => ("**", "**"),
            Inline::Italic { .. } => ("*", "*"),
            Inline::Strike { .. } => ("~~", "~~"),
            Inline::Link { .. } => ("[", ")"),
            Inline::Image { .. } => ("![", ")"),
            Inline::Text { .. } => continue,
        };
        if !(under.starts_with(start) && under.ends_with(end)) {
            return Err(format!("{inline:?} covers {under:?}"));
        }
    }
    Ok(())
}

/// Every span in a document and its problems.
pub fn all_spans(doc: &Document, problems: &[Diagnostic]) -> Vec<Span> {
    let mut spans: Vec<Span> = problems.iter().map(|d| d.span).collect();
    spans.extend(doc.meta.iter().map(|m| m.span));
    block_spans(&doc.blocks, &mut spans);
    spans
}

/// Every `.dmk` file in a folder next to the tests, as `(file name, text)`,
/// sorted by name.
pub fn fixtures(folder: &str) -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(folder);
    let mut files: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "dmk"))
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let text = fs::read_to_string(entry.path()).expect("readable file");
            (name, text)
        })
        .collect();
    files.sort();
    files
}

// ---------------------------------------------------------------------
// Building and comparing inline trees without caring about positions
// ---------------------------------------------------------------------

/// A position that means "don't care" in expected trees.
fn nowhere() -> Span {
    Span::new(0, 0)
}

/// `Inline::Text` with no position.
pub fn text(s: &str) -> Inline {
    Inline::Text {
        text: s.to_string(),
        span: nowhere(),
    }
}

/// `Inline::Code` with no position.
pub fn code(s: &str) -> Inline {
    Inline::Code {
        text: s.to_string(),
        span: nowhere(),
    }
}

/// `Inline::Bold` with no position.
pub fn bold(children: Vec<Inline>) -> Inline {
    Inline::Bold {
        children,
        span: nowhere(),
    }
}

/// `Inline::Italic` with no position.
pub fn italic(children: Vec<Inline>) -> Inline {
    Inline::Italic {
        children,
        span: nowhere(),
    }
}

/// `Inline::Strike` with no position.
pub fn strike(children: Vec<Inline>) -> Inline {
    Inline::Strike {
        children,
        span: nowhere(),
    }
}

/// `Inline::Link` with no position.
pub fn link(label: Vec<Inline>, url: &str) -> Inline {
    Inline::Link {
        label,
        url: url.to_string(),
        span: nowhere(),
    }
}

/// `Inline::Image` with no position.
pub fn image(alt: &str, url: &str) -> Inline {
    Inline::Image {
        alt: alt.to_string(),
        url: url.to_string(),
        span: nowhere(),
    }
}

/// The same nodes with every position removed, so a parsed tree can be
/// compared with one built from the helpers above.
pub fn strip(inlines: &[Inline]) -> Vec<Inline> {
    inlines
        .iter()
        .map(|inline| match inline {
            Inline::Text { text, .. } => self::text(text),
            Inline::Code { text, .. } => code(text),
            Inline::Bold { children, .. } => bold(strip(children)),
            Inline::Italic { children, .. } => italic(strip(children)),
            Inline::Strike { children, .. } => strike(strip(children)),
            Inline::Link { label, url, .. } => link(strip(label), url),
            Inline::Image { alt, url, .. } => image(alt, url),
        })
        .collect()
}
