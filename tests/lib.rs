//! Shared helpers for the test suite in `suite/`.
//! A test file pulls them in with `use docmark_tests::*;`.

use docmark_core::{Block, Diagnostic, Document, Span};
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
];

/// A random document built from [`PIECES`].
pub fn random_source(rng: &mut Rng) -> String {
    let count = 1 + rng.next_u64() % 60;
    (0..count).map(|_| rng.pick(PIECES)).collect()
}

/// Collect every span in a block tree, including nested blocks.
fn block_spans(blocks: &[Block], out: &mut Vec<Span>) {
    for block in blocks {
        match block {
            Block::Heading { span, .. }
            | Block::Paragraph { span, .. }
            | Block::Code { span, .. }
            | Block::Math { span, .. }
            | Block::Table { span, .. } => out.push(*span),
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
                    block_spans(item, out);
                }
            }
        }
    }
}

/// Every span in a document and its problems.
pub fn all_spans(doc: &Document, problems: &[Diagnostic]) -> Vec<Span> {
    let mut spans: Vec<Span> = problems.iter().map(|d| d.span).collect();
    spans.extend(doc.meta.iter().map(|m| m.span));
    block_spans(&doc.blocks, &mut spans);
    spans
}

/// Every `.dm` file in a folder next to the tests, as `(file name, text)`,
/// sorted by name.
pub fn fixtures(folder: &str) -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(folder);
    let mut files: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "dm"))
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let text = fs::read_to_string(entry.path()).expect("readable file");
            (name, text)
        })
        .collect();
    files.sort();
    files
}
