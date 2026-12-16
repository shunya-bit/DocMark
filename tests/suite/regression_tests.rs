//! Regression tests: one test per bug found in the stabilization review.
//! If a bug returns, the matching test here fails first.

use docmark_core::{
    check, lex, parse, parse_inlines, Block, Code, Inline, LineCol, LineIndex, LineKind, MetaValue,
};

/// Helper: the error codes `check` finds.
fn codes(source: &str) -> Vec<Code> {
    check(source).1.iter().map(|d| d.code).collect()
}

// ---------------------------------------------------------------------
// Raw blocks must not swallow the closer of the block around them.
// ---------------------------------------------------------------------

#[test]
fn unclosed_raw_block_leaves_the_outer_closer_alone() {
    for kind in ["code", "math", "table"] {
        // A table body must hold valid rows, or it adds its own error.
        let body = if kind == "table" { "| a |" } else { "foo" };
        let source = format!("::::columns\n:::{kind}\n{body}\n::::\n\n# After\n");
        let (doc, errors) = parse(&source);
        // Exactly one problem: the raw block. The columns block closed fine.
        assert_eq!(errors.len(), 1, "{kind}: {errors:?}");
        assert_eq!(errors[0].code, Code::DM010);
        assert_eq!(doc.blocks.len(), 2, "{kind}: heading must be top level");
        assert!(matches!(doc.blocks[0], Block::Columns { .. }));
        assert!(matches!(doc.blocks[1], Block::Heading { .. }));
    }
}

#[test]
fn raw_block_still_closes_on_its_own_fence() {
    // Same colon count as the container: the inner closer wins, as before.
    let (doc, errors) = parse(":::callout [type=\"info\"]\n:::code\nx\n:::\ny\n:::\n");
    assert!(errors.is_empty(), "{errors:?}");
    assert_eq!(doc.blocks.len(), 1);
}

// ---------------------------------------------------------------------
// Positions: the byte-order mark is invisible.
// ---------------------------------------------------------------------

#[test]
fn bom_does_not_shift_columns() {
    let source = "\u{feff}# A\n:::\n";
    let index = LineIndex::new(source);
    assert_eq!(index.line_col(3), LineCol { line: 1, column: 1 });
    // Offsets inside the BOM clamp to the start of the line.
    assert_eq!(index.line_col(0), LineCol { line: 1, column: 1 });
    assert_eq!(index.line_col(1), LineCol { line: 1, column: 1 });
    assert_eq!(index.line_col(7), LineCol { line: 2, column: 1 });
    // A file that is only a BOM must not panic.
    assert_eq!(
        LineIndex::new("\u{feff}").line_col(3),
        LineCol { line: 1, column: 1 }
    );
}

#[test]
fn diagnostics_in_a_bom_file_report_the_right_column() {
    let source = "\u{feff}:::code\nx\n";
    let (_, errors) = parse(source);
    let pos = LineIndex::new(source).line_col(errors[0].span.start);
    assert_eq!(pos, LineCol { line: 1, column: 1 });
}

// ---------------------------------------------------------------------
// Lists: going too deep is reported, not silently flattened.
// ---------------------------------------------------------------------

/// A list where item `i` is indented `2 * i` spaces.
fn staircase(levels: usize) -> String {
    (0..levels).map(|i| "  ".repeat(i) + "- x\n").collect()
}

#[test]
fn moderately_deep_lists_are_fine() {
    assert!(parse(&staircase(20)).1.is_empty());
}

#[test]
fn excessively_deep_lists_report_dm012() {
    assert!(codes(&staircase(60)).contains(&Code::DM012));
}

// ---------------------------------------------------------------------
// Attributes and metadata: quoting rules.
// ---------------------------------------------------------------------

#[test]
fn attribute_values_can_hold_escaped_quotes_and_backslashes() {
    let (doc, errors) = parse(":::code [lang=\"a\\\"b\" file=\"c\\\\d\"]\n:::\n");
    assert!(errors.is_empty(), "{errors:?}");
    let Block::Code { lang, file, .. } = &doc.blocks[0] else {
        panic!("expected code");
    };
    assert_eq!(lang.as_deref(), Some("a\"b"));
    assert_eq!(file.as_deref(), Some("c\\d"));
}

#[test]
fn malformed_attributes_are_all_reported() {
    let bad = [
        ":::code [lang=rust]\n:::\n",             // no quotes
        ":::code [lang=\"rust]\n:::\n",           // quote never closed
        ":::code [lang=\"a\"file=\"b\"]\n:::\n",  // no space between pairs
        ":::code [lang=\"a\" lang=\"b\"]\n:::\n", // repeated
        ":::code [colour=\"red\"]\n:::\n",        // unknown key
        ":::code [=\"x\"]\n:::\n",                // missing key
        ":::code lang=\"x\"\n:::\n",              // no brackets
    ];
    for source in bad {
        assert!(
            codes(source).contains(&Code::DM003),
            "not reported: {source}"
        );
    }
    // Extra spaces are harmless.
    assert!(codes(":::code [  lang=\"x\"   file=\"y\"  ]\n:::\n").is_empty());
}

#[test]
fn meta_strings_support_escaped_quotes() {
    let source = "@meta {\ntitle: \"say \\\"hi\\\"\"\ntags: [\"a\\\"b\", \"c\"]\n}\n";
    let (doc, errors) = parse(source);
    assert!(errors.is_empty(), "{errors:?}");
    let entries = doc.meta.expect("meta").entries;
    assert_eq!(entries["title"], MetaValue::String("say \"hi\"".into()));
    assert_eq!(
        entries["tags"],
        MetaValue::List(vec!["a\"b".into(), "c".into()])
    );
}

#[test]
fn invalid_meta_values_are_reported() {
    let bad = [
        "@meta {\nx: inf\n}\n",
        "@meta {\nx: NaN\n}\n",
        "@meta {\nx: [1, 2]\n}\n",
        "@meta {\nx: \"open\n}\n",
        "@meta {\nx: \"a\" trailing\n}\n",
        "@meta {\n: \"no key\"\n}\n",
        "@meta {\nx: 1\nx: 2\n}\n",
    ];
    for source in bad {
        assert_eq!(codes(source), [Code::DM004], "source: {source}");
    }
}

#[test]
fn unclosed_meta_is_reported_and_parsing_continues() {
    let (doc, errors) = parse("@meta {\ntitle: \"x\"\n# Heading\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, Code::DM010);
    assert!(matches!(doc.blocks[0], Block::Heading { .. }));
}

// ---------------------------------------------------------------------
// Tables and whitespace.
// ---------------------------------------------------------------------

#[test]
fn table_edge_cases() {
    // Empty cells are fine; a missing closing pipe or a lone pipe is not.
    assert!(codes(":::table\n| | |\n| x | |\n:::\n").is_empty());
    assert_eq!(codes(":::table\n| a | b\n:::\n"), [Code::DM030]);
    assert_eq!(codes(":::table\n|\n:::\n"), [Code::DM030]);
    assert_eq!(codes(":::table\n| a |\nnot a row\n:::\n"), [Code::DM030]);
}

#[test]
fn tabs_are_not_indentation() {
    // Only spaces indent a list. A tab-led line is ordinary text.
    assert_eq!(lex("\t- x")[0].kind, LineKind::Text);
    let (doc, _) = parse("- a\n\t- b\n");
    assert!(matches!(doc.blocks[0], Block::List { .. }));
    assert!(matches!(doc.blocks[1], Block::Paragraph { .. }));
}

// ---------------------------------------------------------------------
// Inline links.
// ---------------------------------------------------------------------

fn link_url(text: &str) -> Option<String> {
    match parse_inlines(text).first() {
        Some(Inline::Link { url, .. }) => Some(url.clone()),
        _ => None,
    }
}

#[test]
fn malformed_links_stay_text() {
    for s in [
        "[a]()", "[a](", "[a](b c)", "[a] (b)", "[](", "[a](b", "[[a]",
    ] {
        assert_eq!(link_url(s), None, "input: {s}");
    }
}

#[test]
fn link_targets_handle_brackets_escapes_and_unicode() {
    assert_eq!(link_url("[a](x_(y))").as_deref(), Some("x_(y)"));
    assert_eq!(link_url(r"[a](x\)y)").as_deref(), Some("x)y"));
    assert_eq!(link_url(r"[a](x\(y)").as_deref(), Some("x(y"));
    assert_eq!(
        link_url("[a](https://例え.jp/é)").as_deref(),
        Some("https://例え.jp/é")
    );
    assert_eq!(link_url("[a](#top)").as_deref(), Some("#top"));
}

#[test]
fn very_long_targets_are_not_links() {
    let long = format!("[a]({})", "x".repeat(5_000));
    assert_eq!(link_url(&long), None);
    let fine = format!("[a]({})", "x".repeat(1_000));
    assert!(link_url(&fine).is_some());
}

#[test]
fn parser_keeps_unsafe_schemes_so_the_renderer_must_filter_them() {
    // Tripwire: the HTML renderer (next milestone) must block this URL.
    // If someone makes the parser drop it instead, update this test.
    assert_eq!(
        link_url("[x](javascript:alert(1))").as_deref(),
        Some("javascript:alert(1)")
    );
}
