//! Blocks inside list items (roadmap step 1.2, design note
//! `docs/design/list-item-blocks.md`).
//!
//! Half of these tests describe what must now work; the other half pin down
//! what must NOT change (plain nested lists, wrapped lines, task items, and
//! the ways a list still ends).

use docmark_core::{check, parse, render_html, Block, Code, Inline, LineIndex};
use docmark_tests::{check_inline_markers, strip, text};

/// What kinds of block are in a list of blocks, e.g. `["paragraph", "code"]`.
fn kinds(blocks: &[Block]) -> Vec<&'static str> {
    blocks
        .iter()
        .map(|block| match block {
            Block::Heading { .. } => "heading",
            Block::Paragraph { .. } => "paragraph",
            Block::Code { .. } => "code",
            Block::Math { .. } => "math",
            Block::Callout { .. } => "callout",
            Block::Quote { .. } => "quote",
            Block::Table { .. } => "table",
            Block::Columns { .. } => "columns",
            Block::List { .. } => "list",
            Block::Rule { .. } => "rule",
        })
        .collect()
}

/// The items of the first block, which must be a list.
fn items(source: &str) -> Vec<docmark_core::ListItem> {
    match parse(source).0.blocks.into_iter().next() {
        Some(Block::List { items, .. }) => items,
        other => panic!("expected a list, got {other:?}"),
    }
}

/// The codes `check` finds.
fn codes(source: &str) -> Vec<Code> {
    check(source).1.iter().map(|d| d.code).collect()
}

fn html(source: &str) -> String {
    render_html(&parse(source).0)
}

// ---------------------------------------------------------------------
// What must now work
// ---------------------------------------------------------------------

#[test]
fn a_code_block_can_sit_under_an_item() {
    let source = "- item\n  :::code [lang=\"rust\"]\n  fn main() {}\n  :::\n";
    let (doc, problems) = parse(source);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(doc.blocks.len(), 1);
    let items = items(source);
    assert_eq!(items.len(), 1);
    assert_eq!(kinds(&items[0].children), ["paragraph", "code"]);
    let Block::Code { lang, content, .. } = &items[0].children[1] else {
        panic!("expected code");
    };
    assert_eq!(lang.as_deref(), Some("rust"));
    assert_eq!(content, "fn main() {}");
}

#[test]
fn every_kind_of_block_can_sit_under_an_item() {
    let cases = [
        ("> quoted", "quote"),
        ("# heading", "heading"),
        ("---", "rule"),
        (":::math\n  E = mc^2\n  :::", "math"),
        (":::table\n  | a | b |\n  | 1 | 2 |\n  :::", "table"),
        (":::callout [type=\"tip\"]\n  inside\n  :::", "callout"),
        ("::::columns\n  left\n  +++\n  right\n  ::::", "columns"),
        ("- nested", "list"),
    ];
    for (body, expected) in cases {
        // The first body line is indented by 2; the others already carry it.
        let source = format!("- item\n  {body}\n");
        let (doc, problems) = parse(&source);
        assert!(problems.is_empty(), "{expected}: {problems:?}");
        assert_eq!(doc.blocks.len(), 1, "{expected}");
        let items = items(&source);
        assert_eq!(
            kinds(&items[0].children),
            ["paragraph", expected],
            "{expected}"
        );
    }
}

#[test]
fn the_numbered_steps_example_from_the_design_note() {
    let source = "\
1. Install the tool:

   :::code [lang=\"bash\"]
   cargo install docmark-cli
   :::

2. Check your documents.

   > Warnings do not fail the check unless you ask.

   - nested bullet
   - another one
";
    let (doc, problems) = parse(source);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(doc.blocks.len(), 1, "one list, not several");
    let items = items(source);
    assert_eq!(items.len(), 2);
    assert_eq!(kinds(&items[0].children), ["paragraph", "code"]);
    assert_eq!(kinds(&items[1].children), ["paragraph", "quote", "list"]);
}

#[test]
fn a_second_paragraph_after_a_blank_line_stays_in_the_item() {
    let source = "- first\n\n  second\n- next\n";
    let items = items(source);
    assert_eq!(items.len(), 2);
    assert_eq!(kinds(&items[0].children), ["paragraph", "paragraph"]);
    assert_eq!(kinds(&items[1].children), ["paragraph"]);
    assert_eq!(parse(source).0.blocks.len(), 1);
}

#[test]
fn text_after_a_nested_list_stays_in_the_item() {
    let items = items("- a\n  - b\n  more\n");
    assert_eq!(
        kinds(&items[0].children),
        ["paragraph", "list", "paragraph"]
    );
}

#[test]
fn a_blank_line_between_items_keeps_one_list() {
    for source in ["- a\n\n- b\n", "1. a\n\n2. b\n", "- a\n\n\n- b\n- c\n"] {
        let (doc, _) = parse(source);
        assert_eq!(doc.blocks.len(), 1, "{source:?}");
    }
    assert_eq!(items("- a\n\n- b\n").len(), 2);
}

#[test]
fn task_items_can_hold_blocks_too() {
    let source = "- [x] done\n  :::code\n  x\n  :::\n- [ ] open\n";
    let items = items(source);
    assert_eq!(items[0].checked, Some(true));
    assert_eq!(kinds(&items[0].children), ["paragraph", "code"]);
    assert_eq!(items[1].checked, Some(false));
}

#[test]
fn lists_inside_quotes_and_callouts_can_hold_blocks() {
    let (doc, problems) = parse("> - a\n>   :::code\n>   x\n>   :::\n");
    assert!(problems.is_empty(), "{problems:?}");
    let Block::Quote { children, .. } = &doc.blocks[0] else {
        panic!("expected a quote");
    };
    let Block::List { items, .. } = &children[0] else {
        panic!("expected a list");
    };
    assert_eq!(kinds(&items[0].children), ["paragraph", "code"]);

    let source = ":::callout [type=\"tip\"]\n- a\n  > q\n:::\nafter\n";
    let (doc, problems) = parse(source);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(kinds(&doc.blocks), ["callout", "paragraph"]);
}

#[test]
fn a_list_in_columns_still_splits_at_the_column_break() {
    let (doc, problems) = parse("::::columns\n- a\n  b\n+++\n- c\n::::\n");
    assert!(problems.is_empty(), "{problems:?}");
    let Block::Columns { columns, .. } = &doc.blocks[0] else {
        panic!("expected columns");
    };
    assert_eq!(columns.len(), 2);
}

// ---------------------------------------------------------------------
// What must NOT change
// ---------------------------------------------------------------------

#[test]
fn the_marker_line_stays_plain_text() {
    for line in ["> x", "# x", "---", ":::code", "+++"] {
        let source = format!("- {line}\n");
        let items = items(&source);
        assert_eq!(kinds(&items[0].children), ["paragraph"], "{line}");
        let Block::Paragraph { inlines, .. } = &items[0].children[0] else {
            panic!("expected text");
        };
        assert_eq!(strip(inlines), [text(line)], "{line}");
    }
}

#[test]
fn unindented_lines_and_other_markers_still_end_the_list() {
    // Lazy text, a new kind of list, and a non-list block all end it.
    assert_eq!(kinds(&parse("- a\nlazy\n").0.blocks), ["list", "paragraph"]);
    assert_eq!(
        kinds(&parse("- a\n\nafter\n").0.blocks),
        ["list", "paragraph"]
    );
    assert_eq!(kinds(&parse("- a\n1. b\n").0.blocks), ["list", "list"]);
    assert_eq!(kinds(&parse("- a\n\n1. b\n").0.blocks), ["list", "list"]);
    assert_eq!(
        kinds(&parse("- a\n# Title\n").0.blocks),
        ["list", "heading"]
    );
    assert_eq!(kinds(&parse("- a\n> q\n").0.blocks), ["list", "quote"]);
}

#[test]
fn wrapped_lines_still_join_the_first_paragraph() {
    let items = items("- first\n  second\n    third\n- next\n");
    assert_eq!(items.len(), 2);
    let Block::Paragraph { inlines, .. } = &items[0].children[0] else {
        panic!("expected text");
    };
    assert_eq!(strip(inlines), [text("first\nsecond\nthird")]);
}

#[test]
fn tabs_are_still_not_indentation() {
    let (doc, _) = parse("- a\n\t:::code\n\tx\n\t:::\n");
    assert_eq!(kinds(&doc.blocks)[0], "list");
    let items = items("- a\n\t:::code\n");
    assert_eq!(kinds(&items[0].children), ["paragraph"]);
}

#[test]
fn a_sibling_one_space_deeper_is_still_a_sibling() {
    // Only 2 or more spaces nest a list; 1 is a sibling, as before.
    let items = items("- a\n - b\n");
    assert_eq!(items.len(), 2);
}

// ---------------------------------------------------------------------
// Errors stay local
// ---------------------------------------------------------------------

#[test]
fn an_unclosed_fence_in_an_item_does_not_swallow_the_next_item() {
    let source = "- a\n  :::code\n  x\n- b\n";
    assert_eq!(codes(source), [Code::DM010]);
    let items = items(source);
    assert_eq!(items.len(), 2, "the next item is still there");
    assert_eq!(kinds(&items[0].children), ["paragraph", "code"]);
    // The error points at the opening line of the fence.
    let (_, problems) = check(source);
    let at = LineIndex::new(source).line_col(problems[0].span.start);
    assert_eq!((at.line, at.column), (2, 3));
}

#[test]
fn code_that_is_not_indented_ends_the_item_and_the_fence_is_unclosed() {
    let source = "- a\n  :::code\nx\n  :::\n";
    let (doc, problems) = parse(source);
    assert!(
        problems.iter().any(|p| p.code == Code::DM010),
        "{problems:?}"
    );
    // `x` is outside the list.
    assert!(doc.blocks.len() >= 2);
}

#[test]
fn a_closing_fence_of_the_enclosing_block_ends_the_item_body() {
    // The callout's closer is not indented, so it cannot belong to the item.
    let source = ":::callout [type=\"tip\"]\n- a\n  :::code\n  x\n:::\n";
    let (doc, problems) = parse(source);
    assert_eq!(kinds(&doc.blocks), ["callout"], "{problems:?}");
    assert_eq!(
        problems.iter().map(|p| p.code).collect::<Vec<_>>(),
        [Code::DM010],
        "only the code block is unclosed; the callout closes normally"
    );
}

// ---------------------------------------------------------------------
// Positions
// ---------------------------------------------------------------------

#[test]
fn positions_inside_item_bodies_are_exact() {
    let source = "1. one **b**\n\n   second [l](u) para\n\n   :::code\n   x\n   :::\n2. two\n";
    let doc = parse(source).0;
    check_inline_markers(source, &doc).expect("markers hold");
    let items = items(source);
    // The item covers all of its lines but not the next item.
    let item = &items[0];
    assert_eq!(
        &source[item.span.start as usize..item.span.end as usize],
        "1. one **b**\n\n   second [l](u) para\n\n   :::code\n   x\n   :::"
    );
    // The code block starts at its opener, not at the start of the line.
    let Block::Code { span, .. } = &item.children[2] else {
        panic!("expected code");
    };
    assert_eq!(
        &source[span.start as usize..span.end as usize],
        ":::code\n   x\n   :::"
    );
}

#[test]
fn item_and_list_positions_stop_at_the_last_real_line() {
    // Blank lines after an item or a list are not part of it.
    let source = "- a\n  b\n\n\nafter\n";
    let doc = parse(source).0;
    let Block::List { span, items, .. } = &doc.blocks[0] else {
        panic!("expected a list");
    };
    assert_eq!(&source[span.start as usize..span.end as usize], "- a\n  b");
    assert_eq!(
        &source[items[0].span.start as usize..items[0].span.end as usize],
        "- a\n  b"
    );
    // The same holds for a blank line between two items.
    let source = "- a\n\n- b\n";
    let first = &self::items(source)[0];
    assert_eq!(
        &source[first.span.start as usize..first.span.end as usize],
        "- a"
    );
}

#[test]
fn warnings_inside_item_bodies_point_at_the_exact_place() {
    let source = "- a\n\n  see [bad](javascript:x) here\n";
    let (_, problems) = check(source);
    assert_eq!(problems.len(), 1);
    let at = LineIndex::new(source).line_col(problems[0].span.start);
    assert_eq!((at.line, at.column), (3, 7));
    // Markdown habits are found in item bodies too.
    let (_, problems) = check("- a\n  ```rust\n  x\n  ```\n");
    assert!(
        problems.iter().any(|p| p.code == Code::DM060),
        "{problems:?}"
    );
}

#[test]
fn quotes_inside_items_keep_their_positions() {
    let source = "- a\n  > quoted **b**\n";
    let doc = parse(source).0;
    check_inline_markers(source, &doc).expect("markers hold");
    let items = items(source);
    let Block::Quote { children, .. } = &items[0].children[1] else {
        panic!("expected a quote");
    };
    let Block::Paragraph { inlines, .. } = &children[0] else {
        panic!("expected text");
    };
    assert!(matches!(inlines[1], Inline::Bold { .. }));
}

// ---------------------------------------------------------------------
// Limits
// ---------------------------------------------------------------------

/// A staircase of `levels` nested items, ending in some text.
fn staircase(levels: usize) -> String {
    (0..levels)
        .map(|i| "  ".repeat(i) + "- x\n")
        .collect::<String>()
}

#[test]
fn moderately_nested_items_are_fine() {
    assert!(codes(&staircase(20)).is_empty());
}

#[test]
fn items_nested_past_the_limit_report_dm012_and_keep_their_text() {
    let source = staircase(60) + &"  ".repeat(60) + "important text\n";
    let (doc, problems) = parse(&source);
    assert!(
        problems.iter().any(|p| p.code == Code::DM012),
        "{problems:?}"
    );
    assert!(format!("{doc:?}").contains("important text"));
}

#[test]
fn deep_items_with_code_do_not_leak_their_contents() {
    // Code under a very deep item must not turn into headings outside it.
    let mut source = staircase(40);
    source.push_str(&format!(
        "{}:::code\n{}# not a heading\n{}:::\n",
        "  ".repeat(40),
        "  ".repeat(40),
        "  ".repeat(40)
    ));
    let (doc, _) = parse(&source);
    assert!(
        !format!("{doc:?}").contains("Heading"),
        "leaked as a heading"
    );
}

#[test]
fn large_and_hostile_item_bodies_are_handled_quickly() {
    let started = std::time::Instant::now();
    let sources = [
        "- x\n  :::code\n  y\n  :::\n".repeat(20_000),
        "- a\n\n  b\n".repeat(30_000),
        "- x\n  - x\n    - x\n      > q\n".repeat(10_000),
        "- a\n  :::code\n".repeat(20_000),
        staircase(600),
    ];
    for source in &sources {
        let (doc, problems) = check(source);
        assert!(!doc.blocks.is_empty());
        let _ = problems;
    }
    assert!(started.elapsed().as_secs() < 20, "item bodies are too slow");
}

// ---------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------

#[test]
fn tight_items_render_as_before() {
    assert_eq!(
        html("- a\n  1. b\n- c\n"),
        "<ul>\n<li>a\n<ol>\n<li>b</li>\n</ol>\n</li>\n<li>c</li>\n</ul>\n"
    );
}

#[test]
fn an_item_with_several_paragraphs_wraps_them_all_in_p() {
    assert_eq!(
        html("- a\n\n  second\n- c\n"),
        "<ul>\n<li>\n<p>a</p>\n<p>second</p>\n</li>\n<li>c</li>\n</ul>\n"
    );
}

#[test]
fn blocks_in_items_render_after_the_item_text() {
    let out = html("- run it\n  :::code [lang=\"sh\"]\n  ls\n  :::\n");
    assert_eq!(
        out,
        "<ul>\n<li>run it\n<figure class=\"dm-code\">\n<pre><code class=\"language-sh\">ls</code></pre>\n</figure>\n</li>\n</ul>\n"
    );
    let out = html("- a\n  > q\n");
    assert_eq!(
        out,
        "<ul>\n<li>a\n<blockquote>\n<p>q</p>\n</blockquote>\n</li>\n</ul>\n"
    );
}

#[test]
fn items_with_a_leading_blank_style_still_render_task_checkboxes() {
    let out = html("- [x] done\n\n  more\n");
    assert!(
        out.contains("<li class=\"dm-task\"><input type=\"checkbox\" disabled checked>"),
        "{out}"
    );
    assert!(out.contains("<p>more</p>"), "{out}");
}
