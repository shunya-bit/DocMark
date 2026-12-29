//! Regression tests: one test per bug found in the stabilization review.
//! If a bug returns, the matching test here fails first.

use docmark_core::{
    check, lex, parse, parse_inlines, Block, Code, Inline, LineCol, LineIndex, LineKind, MetaValue,
};
use docmark_tests::{code, strip, text};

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
    // A table whose only rows are bad also warns that nothing usable is left.
    assert_eq!(
        codes(":::table\n| a | b\n:::\n"),
        [Code::DM050, Code::DM030]
    );
    assert_eq!(codes(":::table\n|\n:::\n"), [Code::DM050, Code::DM030]);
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

// ---------------------------------------------------------------------
// Review round: bugs reported against the quote/image/list release.
// ---------------------------------------------------------------------

#[test]
fn plus_plus_plus_is_plain_text_outside_columns() {
    // It must not split a paragraph...
    let (doc, problems) = parse("First line\n+++\nThird line\n");
    assert!(problems.is_empty());
    assert_eq!(doc.blocks.len(), 1);
    let Block::Paragraph { inlines, .. } = &doc.blocks[0] else {
        panic!("expected one paragraph");
    };
    assert_eq!(strip(inlines), [text("First line\n+++\nThird line")]);
    // ...in a quote or a callout either, even when they sit inside columns.
    assert_eq!(parse("> a\n> +++\n> b\n").0.blocks.len(), 1);
    let source = "::::columns\n:::callout [type=\"tip\"]\na\n+++\nb\n:::\n+++\nsecond\n::::\n";
    let (doc, problems) = parse(source);
    assert!(problems.is_empty(), "{problems:?}");
    let Block::Columns { columns, .. } = &doc.blocks[0] else {
        panic!("expected columns");
    };
    assert_eq!(columns.len(), 2, "only the +++ directly in columns splits");
    let Block::Callout { children, .. } = &columns[0][0] else {
        panic!("expected a callout");
    };
    assert_eq!(children.len(), 1, "the +++ inside the callout is text");
}

#[test]
fn plus_plus_plus_still_splits_real_columns() {
    let (doc, _) = parse(":::columns\na\nb\n+++\nc\n:::\n");
    let Block::Columns { columns, .. } = &doc.blocks[0] else {
        panic!("expected columns");
    };
    assert_eq!(columns.len(), 2);
}

/// `depth` nested callouts around some inner source.
fn nested(depth: usize, inner: &str) -> String {
    ":::callout [type=\"tip\"]\n".repeat(depth) + inner + &":::\n".repeat(depth)
}

#[test]
fn raw_blocks_past_the_depth_limit_do_not_leak() {
    for kind in ["code", "math"] {
        let source = nested(40, &format!(":::{kind}\n# not a heading\n:::\n"));
        let (doc, problems) = parse(&source);
        // Raw blocks never recurse, so the limit does not apply to them,
        // and the structure stays balanced: no stray closers.
        assert!(
            !problems.iter().any(|p| p.code == Code::DM011),
            "{kind}: {problems:?}"
        );
        assert!(
            !format!("{doc:?}").contains("Heading"),
            "{kind}: leaked as a heading"
        );
    }
}

#[test]
fn containers_past_the_depth_limit_keep_their_text_and_stay_balanced() {
    let source = nested(40, "# inside\n") + "# after\n";
    let (doc, problems) = parse(&source);
    assert!(problems.iter().any(|p| p.code == Code::DM012));
    assert!(
        !problems.iter().any(|p| p.code == Code::DM011),
        "{problems:?}"
    );
    // The text is kept, and the heading after everything is still top level.
    assert!(format!("{doc:?}").contains("# inside"));
    assert!(matches!(doc.blocks.last(), Some(Block::Heading { .. })));
    // A code block inside an over-deep callout stays text, not a heading.
    let source = nested(40, ":::code\n# raw\n:::\n");
    assert!(!format!("{:?}", parse(&source).0).contains("Heading"));
}

#[test]
fn quotes_past_the_depth_limit_keep_their_text() {
    let source = "> ".repeat(40) + "important text\n";
    let (doc, problems) = parse(&source);
    assert!(problems.iter().any(|p| p.code == Code::DM012));
    assert!(format!("{doc:?}").contains("important text"));
}

#[test]
fn a_late_meta_header_is_kept_when_there_is_no_early_one() {
    let (doc, problems) = parse("# H\n\n@meta {\ntitle: \"late\"\n}\n");
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].code, Code::DM001);
    let meta = doc.meta.expect("the late header is still used");
    assert_eq!(meta.entries["title"], MetaValue::String("late".into()));
    // A proper header at the top wins over a late one.
    let (doc, _) = parse("@meta {\ntitle: \"first\"\n}\n\n@meta {\ntitle: \"second\"\n}\n");
    assert_eq!(
        doc.meta.expect("meta").entries["title"],
        MetaValue::String("first".into())
    );
}

#[test]
fn attribute_pairs_need_spaces_not_tabs() {
    assert!(codes(":::code [lang=\"a\"\tfile=\"b\"]\n:::\n").contains(&Code::DM003));
    assert!(codes(":::code [\tlang=\"a\"]\n:::\n").contains(&Code::DM003));
    assert!(codes(":::code [lang=\"a\"   file=\"b\"]\n:::\n").is_empty());
}

#[test]
fn meta_keys_follow_the_attribute_key_rule() {
    for bad in ["foo bar: \"x\"", "a.b: \"x\"", "é: \"x\"", "a:b: \"x\""] {
        let source = format!("@meta {{\n{bad}\n}}\n");
        assert_eq!(codes(&source), [Code::DM004], "{bad}");
    }
    assert!(codes("@meta {\nok-key_1: \"x\"\n}\n").is_empty());
}

#[test]
fn backtick_runs_work_like_commonmark() {
    let parse = |s: &str| strip(&parse_inlines(s));
    // Double backticks can hold a single one.
    assert_eq!(parse("``a`b``"), [code("a`b")]);
    // One space of padding on each side is dropped.
    assert_eq!(parse("`` `x` ``"), [code("`x`")]);
    // A run only closes with a run of the same length.
    assert_eq!(parse("```a``b```"), [code("a``b")]);
    // No partner: the whole run is text, and later spans still work.
    // (Here the lone backticks pair up with each other, as in CommonMark.)
    assert_eq!(
        parse("`` a ` b `c`"),
        [text("`` a "), code("b"), text("c`")]
    );
    assert_eq!(parse("``"), [text("``")]);
    assert_eq!(parse("`a` and `b`").len(), 3);
}

#[test]
fn many_different_backtick_runs_stay_fast() {
    // Runs of length 1, 2, 3, ... with no partners: must not rescan the text.
    let text: String = (1..1_500).map(|n| "`".repeat(n) + " ").collect();
    let started = std::time::Instant::now();
    let _ = parse_inlines(&text);
    assert!(
        started.elapsed().as_secs() < 5,
        "backtick scanning is too slow"
    );
}

#[test]
fn meta_inside_quote_stays_quoted() {
    let (doc, _) = docmark_core::check("> @meta {\n> title: \"Q\"\n> }\n");
    assert!(doc.meta.is_none());
    assert!(matches!(
        doc.blocks.first(),
        Some(docmark_core::Block::Quote { .. })
    ));
}

#[test]
fn unclosed_late_meta_stops_at_blank_line_and_keeps_content() {
    let src = "Intro\n\n@meta {\n\nParagraph after.\n\n- item\n";
    let (doc, problems) = docmark_core::check(src);
    assert!(problems.iter().any(|p| p.code == docmark_core::Code::DM010));
    let html = docmark_core::render_html(&doc);
    assert!(html.contains("Paragraph after."), "{html}");
    assert!(html.contains("item"), "{html}");
}
