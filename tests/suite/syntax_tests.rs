//! Tests for the syntax added after the first parser: quotes, images, list
//! continuation lines, table alignment, tolerant `@meta` and empty blocks.

use docmark_core::{
    check, lex, parse, parse_inlines as parse_with_spans, Alignment, Block, Code, Inline, LineKind,
};
use docmark_tests::{image, link, strip, text};

/// Helper: the codes `check` finds.
fn codes(source: &str) -> Vec<Code> {
    check(source).1.iter().map(|d| d.code).collect()
}

/// Parse inlines and drop the positions, to compare by shape.
fn parse_inlines(source: &str) -> Vec<Inline> {
    strip(&parse_with_spans(source))
}

// ---------------------------------------------------------------------
// Blockquotes
// ---------------------------------------------------------------------

#[test]
fn quote_holds_blocks_and_ends_at_the_first_plain_line() {
    let (doc, problems) = parse("> # Title\n> text\n>\n> - item\nafter\n");
    assert!(problems.is_empty(), "{problems:?}");
    let Block::Quote { children, .. } = &doc.blocks[0] else {
        panic!("expected a quote");
    };
    assert!(matches!(children[0], Block::Heading { level: 1, .. }));
    assert!(matches!(children[1], Block::Paragraph { .. }));
    assert!(matches!(children[2], Block::List { .. }));
    // No lazy continuation: the plain line is outside the quote.
    assert!(matches!(doc.blocks[1], Block::Paragraph { .. }));
}

#[test]
fn quotes_nest_and_the_marker_space_is_optional() {
    let (doc, _) = parse(">a\n> > b\n");
    let Block::Quote { children, .. } = &doc.blocks[0] else {
        panic!("expected a quote");
    };
    assert!(matches!(children[1], Block::Quote { .. }));
}

#[test]
fn quote_spans_point_into_the_real_source() {
    // The paragraph inside starts after "> " (byte 2), not at 0.
    let (doc, _) = parse("> hi\n");
    let Block::Quote { children, span } = &doc.blocks[0] else {
        panic!("expected a quote");
    };
    assert_eq!((span.start, span.end), (0, 4));
    let Block::Paragraph { span, .. } = &children[0] else {
        panic!("expected a paragraph");
    };
    assert_eq!((span.start, span.end), (2, 4));
}

#[test]
fn fences_inside_a_quote_cannot_escape_it() {
    // The quote ends before the closer, so the code block is unclosed.
    assert_eq!(codes("> :::code\n> x\n:::\n"), [Code::DM010, Code::DM011]);
    // A block closed inside the quote is fine.
    assert!(codes("> :::code\n> x\n> :::\n").is_empty());
}

#[test]
fn a_backslash_makes_a_line_start_literally() {
    let (doc, _) = parse("\\> not a quote\n");
    let Block::Paragraph { inlines, .. } = &doc.blocks[0] else {
        panic!("expected a paragraph");
    };
    assert_eq!(strip(inlines), [text("> not a quote")]);
    // Indented, it is not a quote either.
    assert!(matches!(lex(" > x")[0].kind, LineKind::Text));
}

#[test]
fn very_deep_quotes_report_dm012_instead_of_overflowing() {
    let deep = "> ".repeat(500) + "x\n";
    assert!(codes(&deep).contains(&Code::DM012));
    let mixed = "> :::callout [type=\"tip\"]\n".repeat(200);
    let _ = check(&mixed);
}

// ---------------------------------------------------------------------
// Images
// ---------------------------------------------------------------------

#[test]
fn images_parse_with_plain_text_alt() {
    assert_eq!(
        parse_inlines("![a **b** `c`](x.png)"),
        [image("a b c", "x.png")]
    );
    assert_eq!(
        parse_inlines("see ![](x.png)"),
        [text("see "), image("", "x.png")]
    );
}

#[test]
fn images_and_links_can_be_combined() {
    let nodes = parse_inlines("[![logo](a.png)](home.html)");
    let [Inline::Link { label, url, .. }] = nodes.as_slice() else {
        panic!("expected one link: {nodes:?}");
    };
    assert_eq!(url, "home.html");
    assert!(matches!(label[0], Inline::Image { .. }));
}

#[test]
fn broken_image_syntax_stays_text() {
    for s in ["![a](", "![a]", "![a] (x)", "!", "a ! b", "![", "![a]()"] {
        assert!(
            !parse_inlines(s)
                .iter()
                .any(|n| matches!(n, Inline::Image { .. })),
            "{s}"
        );
    }
    // Escaped: a literal "!" followed by a normal link.
    assert_eq!(
        parse_inlines(r"\![a](b)"),
        [text("!"), link(vec![text("a")], "b")]
    );
}

#[test]
fn blocked_image_targets_warn() {
    let problems = check("![x](javascript:alert(1))\n").1;
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].code, Code::DM040);
    assert!(
        problems[0].message.contains("image"),
        "{}",
        problems[0].message
    );
    assert!(codes("![x](pic.png)\n").is_empty());
}

// ---------------------------------------------------------------------
// List continuation lines
// ---------------------------------------------------------------------

fn item_texts(source: &str) -> Vec<String> {
    let Block::List { items, .. } = &parse(source).0.blocks[0] else {
        panic!("expected a list");
    };
    items
        .iter()
        .map(|item| match &item.children[0] {
            Block::Paragraph { inlines, .. } => match inlines.as_slice() {
                [Inline::Text { text, .. }] => text.clone(),
                other => format!("{other:?}"),
            },
            _ => String::new(),
        })
        .collect()
}

#[test]
fn indented_lines_continue_a_list_item() {
    let source = "- first line\n  second line\n    third line\n- next\n";
    assert_eq!(parse(source).0.blocks.len(), 1, "still one list");
    assert_eq!(
        item_texts(source),
        ["first line\nsecond line\nthird line", "next"]
    );
}

#[test]
fn continuation_works_in_nested_and_numbered_lists() {
    let source = "1. one\n   still one\n   - nested\n     nested too\n2. two\n";
    let (doc, problems) = parse(source);
    assert!(problems.is_empty());
    let Block::List { items, .. } = &doc.blocks[0] else {
        panic!("expected a list");
    };
    assert_eq!(items.len(), 2);
    let Block::List { items: inner, .. } = &items[0].children[1] else {
        panic!("expected a nested list");
    };
    let Block::Paragraph { inlines, .. } = &inner[0].children[0] else {
        panic!("expected text");
    };
    assert_eq!(strip(inlines), [text("nested\nnested too")]);
}

#[test]
fn unindented_text_ends_the_list() {
    // Text that is not indented, with or without a blank line, ends the list.
    for source in ["- a\nlazy\n", "- a\n\nafter\n"] {
        let blocks = parse(source).0.blocks;
        assert_eq!(blocks.len(), 2, "{source:?}");
        assert!(matches!(blocks[1], Block::Paragraph { .. }));
    }
    // (Indented text after a blank line now belongs to the item: see
    // `list_blocks_tests.rs`, which covers blocks inside list items.)
}

// ---------------------------------------------------------------------
// Table alignment
// ---------------------------------------------------------------------

#[test]
fn separator_row_sets_alignment() {
    let (doc, problems) =
        parse(":::table\n| a | b | c | d |\n|:--|:-:|--:|---|\n| 1 | 2 | 3 | 4 |\n:::\n");
    assert!(problems.is_empty());
    let Block::Table {
        alignments, rows, ..
    } = &doc.blocks[0]
    else {
        panic!("expected a table");
    };
    assert_eq!(
        alignments,
        &[
            Alignment::Left,
            Alignment::Center,
            Alignment::Right,
            Alignment::None
        ]
    );
    assert_eq!(rows.len(), 1);
}

#[test]
fn tables_without_a_separator_row_have_no_alignment() {
    let Block::Table { alignments, .. } =
        &parse(":::table\n| a | b |\n| 1 | 2 |\n:::\n").0.blocks[0]
    else {
        panic!("expected a table");
    };
    assert_eq!(alignments, &[Alignment::None, Alignment::None]);
}

// ---------------------------------------------------------------------
// @meta spacing
// ---------------------------------------------------------------------

#[test]
fn meta_header_tolerates_spacing_around_the_brace() {
    for opener in ["@meta {", "@meta{", "@meta   {", "@meta { "] {
        let source = format!("{opener}\ntitle: \"x\"\n}}\n\n# H\n");
        let (doc, problems) = parse(&source);
        assert!(problems.is_empty(), "{opener:?}: {problems:?}");
        assert!(doc.meta.is_some(), "{opener:?}");
        assert_eq!(doc.blocks.len(), 1, "{opener:?}");
    }
    // The keyword is lowercase only; anything else is ordinary text.
    assert!(parse("@META {\n}\n").0.meta.is_none());
    assert!(parse("@metadata {\n}\n").0.meta.is_none());
}

// ---------------------------------------------------------------------
// Empty blocks
// ---------------------------------------------------------------------

#[test]
fn empty_blocks_get_a_warning() {
    for source in [
        ":::columns\n:::\n",
        ":::columns\nx\n+++\n:::\n",
        ":::table\n:::\n",
        ":::callout [type=\"tip\"]\n:::\n",
        ">\n",
    ] {
        assert_eq!(codes(source), [Code::DM050], "{source:?}");
    }
    // Filled blocks, and a table that is only a header, are fine.
    for source in [
        ":::columns\nx\n+++\ny\n:::\n",
        ":::table\n| a |\n:::\n",
        ":::callout [type=\"tip\"]\nx\n:::\n",
        "> x\n",
    ] {
        assert!(codes(source).is_empty(), "{source:?}");
    }
}
