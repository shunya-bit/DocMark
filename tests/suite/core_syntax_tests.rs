//! Tests for exact inline positions and the syntax finished in 0.1.x:
//! horizontal rules, `~~strikethrough~~` and task lists.

use docmark_core::{check, parse, parse_inlines, render_html, Block, Code, Inline, LineIndex};
use docmark_tests::{bold, check_inline_markers, code, strike, strip, text};

/// The source text an inline node covers.
fn under<'a>(source: &'a str, inline: &Inline) -> &'a str {
    let span = inline.span();
    &source[span.start as usize..span.end as usize]
}

/// The inlines of the first paragraph (or heading) in a document.
fn first_inlines(source: &str) -> Vec<Inline> {
    match parse(source).0.blocks.into_iter().next() {
        Some(Block::Paragraph { inlines, .. } | Block::Heading { inlines, .. }) => inlines,
        other => panic!("expected a paragraph or heading, got {other:?}"),
    }
}

// ---------------------------------------------------------------------
// Exact positions
// ---------------------------------------------------------------------

#[test]
fn every_inline_kind_knows_its_exact_bytes() {
    let source = "Say **bold** and *it* and ~~old~~ and `code` and [a](u) and ![b](p.png) ok\n";
    let nodes = first_inlines(source);
    let seen: Vec<&str> = nodes.iter().map(|n| under(source, n)).collect();
    assert_eq!(
        seen,
        [
            "Say ",
            "**bold**",
            " and ",
            "*it*",
            " and ",
            "~~old~~",
            " and ",
            "`code`",
            " and ",
            "[a](u)",
            " and ",
            "![b](p.png)",
            " ok"
        ]
    );
}

#[test]
fn nested_nodes_and_escapes_have_exact_bytes() {
    let source = "x **a *b* \\* c** y\n";
    let nodes = first_inlines(source);
    let Inline::Bold { children, .. } = &nodes[1] else {
        panic!("expected bold");
    };
    assert_eq!(under(source, &nodes[1]), "**a *b* \\* c**");
    assert_eq!(under(source, &children[1]), "*b*");
    // The escape `\*` is one character of text but two bytes of source.
    assert_eq!(under(source, &children[2]), " \\* c");
    assert_eq!(strip(children)[2], text(" * c"));
}

#[test]
fn positions_survive_wrapped_lines_and_indentation() {
    // The second line is indented; the bold spans the line break.
    let source = "first **bold\n    text** last\n";
    let nodes = first_inlines(source);
    assert_eq!(under(source, &nodes[1]), "**bold\n    text**");
    check_inline_markers(source, &parse(source).0).expect("markers hold");
    // Headings, list items and quotes are positioned in the file, not in
    // their own little piece of text.
    let source = "# Title with `code`\n\n- item [l](u)\n  second line ~~gone~~\n\n> quote **b**\n";
    let doc = parse(source).0;
    check_inline_markers(source, &doc).expect("markers hold");
    let Block::Heading { inlines, .. } = &doc.blocks[0] else {
        panic!("expected a heading");
    };
    assert_eq!(under(source, &inlines[1]), "`code`");
    let Block::List { items, .. } = &doc.blocks[1] else {
        panic!("expected a list");
    };
    let Block::Paragraph { inlines, .. } = &items[0].children[0] else {
        panic!("expected item text");
    };
    assert_eq!(under(source, &inlines[1]), "[l](u)");
    assert_eq!(under(source, &inlines[3]), "~~gone~~");
}

#[test]
fn positions_in_table_cells_survive_escaped_pipes() {
    let source = ":::table\n| a \\| **b** | `c\\|d` | [l](u) |\n| 1 | 2 | 3 |\n:::\n";
    let doc = parse(source).0;
    check_inline_markers(source, &doc).expect("markers hold");
    let Block::Table { headers, .. } = &doc.blocks[0] else {
        panic!("expected a table");
    };
    // The cell text has one `|`, but the source has `\|`: two bytes.
    assert_eq!(strip(&headers[0])[0], text("a | "));
    assert_eq!(under(source, &headers[0][1]), "**b**");
    assert_eq!(under(source, &headers[1][0]), "`c\\|d`");
    assert_eq!(strip(&headers[1])[0], code("c|d"));
    assert_eq!(under(source, &headers[2][0]), "[l](u)");
}

#[test]
fn blocked_links_are_reported_at_the_exact_link() {
    let source = "Some text [bad](javascript:x) and more\n\n- ok [also bad](vbscript:y)\n";
    let (_, problems) = check(source);
    assert_eq!(problems.len(), 2);
    let index = LineIndex::new(source);
    let first = index.line_col(problems[0].span.start);
    assert_eq!((first.line, first.column), (1, 11));
    assert_eq!(
        &source[problems[0].span.start as usize..problems[0].span.end as usize],
        "[bad](javascript:x)"
    );
    let second = index.line_col(problems[1].span.start);
    assert_eq!((second.line, second.column), (3, 6));
    assert_eq!(problems[1].code, Code::DM040);
}

#[test]
fn public_parse_inlines_reports_positions_inside_its_text() {
    let nodes = parse_inlines("a **b**");
    assert_eq!(nodes[1].span().start, 2);
    assert_eq!(nodes[1].span().end, 7);
}

// ---------------------------------------------------------------------
// Horizontal rules
// ---------------------------------------------------------------------

#[test]
fn three_or_more_dashes_or_stars_make_a_rule() {
    for rule in ["---", "***", "-----", "*****"] {
        let source = format!("above\n{rule}\nbelow\n");
        let blocks = parse(&source).0.blocks;
        assert_eq!(blocks.len(), 3, "{rule}");
        assert!(matches!(blocks[1], Block::Rule { .. }), "{rule}");
    }
    assert_eq!(
        render_html(&parse("a\n\n---\n\nb\n").0),
        "<p>a</p>\n<hr>\n<p>b</p>\n"
    );
}

#[test]
fn rule_look_alikes_are_not_rules() {
    for line in [
        "--",
        "**",
        "-*-",
        "--- x",
        "***bold***",
        "  ---",
        "- - -",
        "-- -",
    ] {
        let blocks = parse(&format!("{line}\n")).0.blocks;
        assert!(
            !blocks.iter().any(|b| matches!(b, Block::Rule { .. })),
            "{line:?}"
        );
    }
}

#[test]
fn rules_work_inside_quotes_columns_and_callouts() {
    let (doc, problems) = parse("> a\n> ---\n> b\n");
    assert!(problems.is_empty());
    let Block::Quote { children, .. } = &doc.blocks[0] else {
        panic!("expected a quote");
    };
    assert!(matches!(children[1], Block::Rule { .. }));
    assert!(check(":::callout [type=\"tip\"]\n---\n:::\n").1.is_empty());
    assert!(check("::::columns\na\n+++\n---\n::::\n").1.is_empty());
}

#[test]
fn table_separator_rows_are_not_rules() {
    // Inside a table block the lines are raw rows, so `|---|` is untouched.
    let doc = parse(":::table\n| a |\n|---|\n| 1 |\n:::\n").0;
    assert!(matches!(doc.blocks[0], Block::Table { .. }));
    assert_eq!(doc.blocks.len(), 1);
}

// ---------------------------------------------------------------------
// Strikethrough
// ---------------------------------------------------------------------

#[test]
fn double_tildes_strike_through() {
    assert_eq!(
        strip(&parse_inlines("a ~~gone~~ b")),
        [text("a "), strike(vec![text("gone")]), text(" b")]
    );
    assert_eq!(
        strip(&parse_inlines("~~**both**~~")),
        [strike(vec![bold(vec![text("both")])])]
    );
    assert_eq!(
        render_html(&parse("~~old~~ new\n").0),
        "<p><del>old</del> new</p>\n"
    );
}

#[test]
fn unmatched_or_spaced_tildes_stay_text() {
    for s in [
        "~~open",
        "close~~",
        "~single~",
        "~~ spaced ~~",
        "~~",
        "~~~~",
        "a ~ b",
    ] {
        let nodes = parse_inlines(s);
        assert!(
            !nodes.iter().any(|n| matches!(n, Inline::Strike { .. })),
            "{s}"
        );
        assert_eq!(strip(&nodes), [text(s)], "{s}");
    }
}

// ---------------------------------------------------------------------
// Task lists
// ---------------------------------------------------------------------

/// The `checked` state of each item of the first list.
fn task_states(source: &str) -> Vec<Option<bool>> {
    let Block::List { items, .. } = &parse(source).0.blocks[0] else {
        panic!("expected a list");
    };
    items.iter().map(|item| item.checked).collect()
}

#[test]
fn task_markers_make_task_items() {
    assert_eq!(
        task_states("- [ ] todo\n- [x] done\n- [X] also done\n- plain\n"),
        [Some(false), Some(true), Some(true), None]
    );
    assert_eq!(
        task_states("1. [x] numbered\n2. [ ] too\n"),
        [Some(true), Some(false)]
    );
    // An empty task is still a task.
    assert_eq!(task_states("- [ ]\n- [x]\n"), [Some(false), Some(true)]);
}

#[test]
fn near_misses_are_ordinary_items() {
    for item in [
        "[] x", "[xx] x", "[x]y", "[ x] x", "[-] x", "\\[ ] x", "a [ ] b",
    ] {
        assert_eq!(task_states(&format!("- {item}\n")), [None], "{item}");
    }
}

#[test]
fn task_text_excludes_the_marker_and_keeps_positions() {
    let source = "- [x] done **bold**\n  second line\n";
    let doc = parse(source).0;
    check_inline_markers(source, &doc).expect("markers hold");
    let Block::List { items, .. } = &doc.blocks[0] else {
        panic!("expected a list");
    };
    let Block::Paragraph { inlines, .. } = &items[0].children[0] else {
        panic!("expected text");
    };
    assert_eq!(strip(inlines)[0], text("done "));
    assert_eq!(under(source, &inlines[0]), "done ");
    // The item covers both of its lines.
    let (start, end) = (items[0].span.start as usize, items[0].span.end as usize);
    assert_eq!(&source[start..end], "- [x] done **bold**\n  second line");
}

#[test]
fn task_items_render_a_read_only_checkbox() {
    let html = render_html(&parse("- [ ] todo\n- [x] done\n- plain\n").0);
    assert_eq!(
        html,
        "<ul>\n<li class=\"dm-task\"><input type=\"checkbox\" disabled> todo</li>\n<li class=\"dm-task\"><input type=\"checkbox\" disabled checked> done</li>\n<li>plain</li>\n</ul>\n"
    );
}
