//! Robustness tests: thousands of random, ugly inputs.
//!
//! No external crate is needed. A tiny random generator builds documents
//! from fragments that are likely to confuse the parser, and every result
//! must satisfy a few rules:
//!   1. No panic, and the run finishes (so parsing always makes progress).
//!   2. The same input always gives the same output.
//!   3. Every span lies inside the file and on a character boundary.
//!
//! A failure prints the exact input and seed so it can be replayed.

use docmark_core::{check, Block, Diagnostic, Document, Span};

/// Small deterministic random generator (xorshift64).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[(self.next() % items.len() as u64) as usize]
    }
}

/// Fragments that exercise every special case in the lexer and parsers.
const PIECES: &[&str] = &[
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
];

/// Collect every span in a document, including nested blocks.
fn block_spans(blocks: &[Block], out: &mut Vec<Span>) {
    for block in blocks {
        match block {
            Block::Heading { span, .. }
            | Block::Paragraph { span, .. }
            | Block::Code { span, .. }
            | Block::Math { span, .. }
            | Block::Table { span, .. } => out.push(*span),
            Block::Callout { span, children, .. } => {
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

fn all_spans(doc: &Document, problems: &[Diagnostic]) -> Vec<Span> {
    let mut spans: Vec<Span> = problems.iter().map(|d| d.span).collect();
    spans.extend(doc.meta.iter().map(|m| m.span));
    block_spans(&doc.blocks, &mut spans);
    spans
}

#[test]
fn random_documents_never_break_the_rules() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for round in 0..4_000 {
        let pieces = 1 + rng.next() % 60;
        let source: String = (0..pieces).map(|_| rng.pick(PIECES)).collect();

        let (doc, problems) = check(&source);

        // Rule 2: determinism.
        let (doc2, problems2) = check(&source);
        assert!(
            doc == doc2 && problems == problems2,
            "round {round}: not deterministic for {source:?}"
        );

        // Rule 3: spans are valid.
        for span in all_spans(&doc, &problems) {
            let (start, end) = (span.start as usize, span.end as usize);
            assert!(
                start <= end
                    && end <= source.len()
                    && source.is_char_boundary(start)
                    && source.is_char_boundary(end),
                "round {round}: bad span {span:?} for {source:?}"
            );
        }
    }
}

#[test]
fn deep_and_repetitive_input_is_handled() {
    let big: Vec<String> = vec![
        ":::callout [type=\"tip\"]\n".repeat(50_000),
        "- x\n  - x\n".repeat(20_000),
        "**a *b `c [d](e)".repeat(10_000),
        "::::columns\n:::code\n".repeat(10_000),
        "# h {#same}\n".repeat(50_000),
        "|".repeat(200_000),
    ];
    for source in &big {
        let (doc, problems) = check(source);
        for span in all_spans(&doc, &problems) {
            assert!(span.end as usize <= source.len());
        }
    }
}
