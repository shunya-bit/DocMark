//! Tests for the Markdown-habit warning (`DM060`).
//!
//! The rule that matters most: a warning should almost never be wrong. So
//! half of these tests are about text that must NOT be flagged.

use docmark_core::{check, Code, Diagnostic, LineIndex};

/// The `DM060` warnings for some source.
fn habits(source: &str) -> Vec<Diagnostic> {
    check(source)
        .1
        .into_iter()
        .filter(|d| d.code == Code::DM060)
        .collect()
}

/// Line and column (as `"line:column"`) of each `DM060` warning.
fn places(source: &str) -> Vec<String> {
    let index = LineIndex::new(source);
    habits(source)
        .iter()
        .map(|d| {
            let at = index.line_col(d.span.start);
            format!("{}:{}", at.line, at.column)
        })
        .collect()
}

/// The source text a warning points at.
fn pointed_at<'a>(source: &'a str, problem: &Diagnostic) -> &'a str {
    &source[problem.span.start as usize..problem.span.end as usize]
}

// ---------------------------------------------------------------------
// Code fences
// ---------------------------------------------------------------------

#[test]
fn markdown_code_fences_are_flagged_once_per_paragraph() {
    for fence in [
        "```",
        "```rust",
        "~~~",
        "~~~python",
        "````",
        "```c++",
        "```f#",
    ] {
        let source = format!("{fence}\nsome code\n{fence}\n");
        let found = habits(&source);
        assert_eq!(found.len(), 1, "{fence}: {found:?}");
        assert_eq!(pointed_at(&source, &found[0]), fence);
    }
}

#[test]
fn a_fence_split_by_a_blank_line_warns_on_each_part() {
    // The opening and closing lines end up in different paragraphs.
    let source = "```\nfirst\n\nsecond\n```\n";
    assert_eq!(places(source), ["1:1", "5:1"]);
}

#[test]
fn things_that_only_look_like_fences_are_not_flagged() {
    for text in [
        "``code``",          // double backticks: an ordinary code span
        "```inline```",      // a one-line code span
        "```not a fence```", // a code span with spaces
        "`` ``` ``",         // a fence shown inside a code span
        "~~strike~~",        // strikethrough
        "~~ ~~",             // two tildes only
        "``` with words",    // a space and words after the backticks
    ] {
        assert!(habits(&format!("{text}\n")).is_empty(), "{text}");
    }
}

#[test]
fn fences_inside_raw_blocks_are_never_inspected() {
    // A document about Markdown must be able to show a fence.
    let source = ":::code [lang=\"markdown\"]\n```rust\nfn main() {}\n```\n:::\n";
    assert!(habits(source).is_empty());
    assert!(habits(":::math\n```\n:::\n").is_empty());
}

// ---------------------------------------------------------------------
// Table separator rows
// ---------------------------------------------------------------------

#[test]
fn markdown_table_separators_are_flagged() {
    for separator in [
        "|---|---|",
        "| --- | --- |",
        "|:---|---:|",
        "| :---: | :---: |",
        "---|---",
        "|-|-|",
        "|---|",
    ] {
        let source = format!("| a | b |\n{separator}\n| 1 | 2 |\n");
        let found = habits(&source);
        assert_eq!(found.len(), 1, "{separator}: {found:?}");
        assert_eq!(pointed_at(&source, &found[0]), separator);
    }
}

#[test]
fn table_look_alikes_are_not_flagged() {
    for text in [
        "a | b",
        "left | right",
        "| a | b |",
        "|  |  |",
        "just --- dashes",
        "| --- text |",
        "|---|x|",
        "- | -x",
    ] {
        assert!(habits(&format!("{text}\n")).is_empty(), "{text}");
    }
}

#[test]
fn real_tables_with_a_separator_row_are_not_flagged() {
    // Inside :::table the `|---|` row is allowed and means alignment.
    let source = ":::table\n| a | b |\n|:--|--:|\n| 1 | 2 |\n:::\n";
    assert!(habits(source).is_empty());
}

// ---------------------------------------------------------------------
// YAML front matter
// ---------------------------------------------------------------------

#[test]
fn yaml_front_matter_is_flagged_at_the_opening_line() {
    let source = "---\ntitle: Hello\ntags: [a, b]\nauthor-name: Ada\n---\n\n# Body\n";
    let found = habits(source);
    assert_eq!(found.len(), 1);
    assert_eq!(pointed_at(source, &found[0]), "---");
    assert_eq!(places(source), ["1:1"]);
    // Blank lines and a byte-order mark before it are fine.
    assert_eq!(habits("\n\n---\nkey: v\n---\n").len(), 1);
    assert_eq!(habits("\u{feff}---\nkey: v\n---\n").len(), 1);
    // YAML lists and indented lines belong to it.
    assert_eq!(habits("---\ntags:\n  - a\n  - b\nkey: v\n---\n").len(), 1);
}

#[test]
fn rules_that_are_not_front_matter_are_not_flagged() {
    for source in [
        "# Title\n\n---\nkey: value\n---\n",    // not at the top
        "---\n\n# Heading\n",                   // a rule and a heading
        "---\nSome prose here.\n---\n",         // no key: value line
        "---\nNote that: this is prose\n---\n", // first line is not a plain key
        "---\ntitle: x\n",                      // never closed
        "text\n---\nkey: v\n---\n",             // text comes first
        "@meta {\ntitle: \"x\"\n}\n\n---\nkey: v\n---\n", // a real header came first
    ] {
        assert!(habits(source).is_empty(), "{source:?}");
    }
}

// ---------------------------------------------------------------------
// _italic_ and __bold__
// ---------------------------------------------------------------------

#[test]
fn underscore_emphasis_is_flagged_with_exact_positions() {
    let source = "this is _italic_ and __bold__ text\n";
    let found = habits(source);
    assert_eq!(found.len(), 2);
    assert_eq!(pointed_at(source, &found[0]), "_italic_");
    assert_eq!(pointed_at(source, &found[1]), "__bold__");
    assert!(found[0].message.contains("*text* for italic"));
    assert!(found[1].message.contains("**text** for bold"));
    assert_eq!(places(source), ["1:9", "1:22"]);
}

#[test]
fn emphasis_is_found_after_brackets_and_before_punctuation() {
    for text in [
        "(_italic_)",
        "\"_italic_\"",
        "[_italic_]",
        "_italic_.",
        "_italic_, and",
        "see _two words_!",
        "_start_ of line",
        "end of _line_",
    ] {
        assert_eq!(habits(&format!("{text}\n")).len(), 1, "{text}");
    }
}

#[test]
fn identifiers_paths_and_escapes_are_not_flagged() {
    for text in [
        "snake_case_name",
        "a_b_c",
        "my_file_name.txt",
        "https://example.com/some_path_here",
        "\\_not italic\\_", // escaped
        "_unclosed",
        "unopened_",
        "_ spaced _",
        "__ spaced __",
        "___triple___",
        "100_000_000",
        "_",
        "__",
        "a _b",
        "x_ y _z",
        // A mark right after a letter cannot open, even if a later one could close.
        "foo_bar_ baz",
        "snake_case_.",
        "name_one_two_ end",
        "wrap__bold__ text",
    ] {
        assert!(habits(&format!("{text}\n")).is_empty(), "{text}");
    }
}

#[test]
fn dunder_names_are_flagged_because_markdown_would_make_them_bold() {
    // Documented behaviour: `__init__.py` is bold "init" in Markdown, so a
    // Markdown writer may have meant that. The fix is a code span or `\_`.
    assert_eq!(habits("see __init__.py for details\n").len(), 1);
    assert!(habits("see `__init__.py` for details\n").is_empty());
    assert!(habits("see \\_\\_init\\_\\_.py for details\n").is_empty());
}

#[test]
fn underscores_in_code_are_never_flagged() {
    assert!(habits("use `_italic_` for that\n").is_empty());
    assert!(habits(":::code\n_italic_ and __bold__\n:::\n").is_empty());
    assert!(habits("[pic.png]\n").is_empty());
}

#[test]
fn emphasis_habits_are_found_in_every_kind_of_text() {
    for source in [
        "# Title with _italic_\n",
        "- list _item_\n",
        "> quote with _italic_\n",
        ":::callout [type=\"tip\"]\nbody with _italic_\n:::\n",
        "::::columns\na _b_\n+++\nc\n::::\n",
        ":::table\n| _head_ |\n| cell |\n:::\n",
        "**bold with _italic_ inside**\n",
        "[a _link_ label](#x)\n",
        "wrapped\nline with _italic_\n",
    ] {
        assert_eq!(habits(source).len(), 1, "{source:?}");
    }
}

#[test]
fn habits_inside_quotes_and_lists_are_found_with_exact_positions() {
    // Lines in a quote still carry `> ` in the file; the warning skips it.
    let source = "> intro\n> ```rust\n> code\n";
    assert_eq!(places(source), ["2:3"]);
    let source = "- item\n  |---|---|\n";
    assert_eq!(places(source), ["2:3"]);
}

// ---------------------------------------------------------------------
// How it fits in
// ---------------------------------------------------------------------

#[test]
fn it_is_only_a_warning_and_never_changes_the_output() {
    let (_, problems) = check("```rust\nx\n```\n");
    assert!(problems
        .iter()
        .all(|p| p.severity == docmark_core::Severity::Warning));
}

#[test]
fn the_showcase_and_other_valid_documents_stay_clean() {
    for (name, text) in docmark_tests::fixtures("valid") {
        assert!(habits(&text).is_empty(), "{name}");
    }
}

#[test]
fn hostile_inputs_are_scanned_in_linear_time() {
    // Many marks that can never close must not cause repeated rescans.
    let sources = [
        "_a ".repeat(300_000),
        "__a ".repeat(200_000),
        "_a _b ".repeat(150_000),
        "```\n".repeat(100_000),
        "|---".repeat(100_000),
        "<".repeat(100_000) + ">",
        "<!--".repeat(100_000),
        "](".repeat(100_000),
    ];
    let started = std::time::Instant::now();
    for source in &sources {
        let _ = habits(source);
    }
    assert!(
        started.elapsed().as_secs() < 10,
        "habit scanning is too slow"
    );
}

#[test]
fn setext_heading_underlines_are_flagged_and_look_alikes_are_not() {
    let flagged = habits("Title\n===\n");
    assert_eq!(flagged.len(), 1);
    assert!(flagged[0].message.contains("heading underline"));

    for clean in [
        "===\n",
        "Title\n==\n",
        "a === b\n",
        ":::code\nTitle\n===\n:::\n",
    ] {
        assert!(habits(clean).is_empty(), "{clean:?}");
    }
}

#[test]
fn trailing_backslash_line_breaks_are_flagged_and_look_alikes_are_not() {
    let flagged = habits("first line\\\nsecond line\n");
    assert_eq!(flagged.len(), 1);
    assert!(flagged[0].message.contains("backslash line break"));

    for clean in [
        "only line\\\n",
        "first line\\\\\nsecond line\n",
        ":::code\nfirst line\\\nsecond line\n:::\n",
    ] {
        assert!(habits(clean).is_empty(), "{clean:?}");
    }
}

#[test]
fn reference_style_links_are_flagged_and_look_alikes_are_not() {
    for src in [
        "[home]: https://example.com\n",
        "[mail]: mailto:a@example.com\n",
        "[doc]: /guide\n",
        "[sec]: #intro\n",
    ] {
        let found = habits(src);
        assert_eq!(found.len(), 1, "{src:?}");
        assert!(found[0].message.contains("reference-style link"));
    }

    for clean in [
        "[note]: just plain prose\n",
        "[]: https://example.com\n",
        ":::code\n[home]: https://example.com\n:::\n",
    ] {
        assert!(habits(clean).is_empty(), "{clean:?}");
    }
}

#[test]
fn top_level_indented_blocks_are_flagged_but_nested_ones_are_not() {
    let flagged = habits("    let x = 1;\n");
    assert_eq!(flagged.len(), 1);
    assert!(flagged[0].message.contains("Indented block"));

    for clean in [
        "   three spaces\n",
        "- item\n    continuation\n",
        ":::code\n    let x = 1;\n:::\n",
    ] {
        assert!(habits(clean).is_empty(), "{clean:?}");
    }
}

#[test]
fn link_and_image_titles_are_flagged_and_look_alikes_are_not() {
    let link = habits("[site](https://example.com \"Example\")\n");
    assert_eq!(link.len(), 1);
    assert!(link[0].message.contains("link title"));

    let img = habits("![pic](a.png 'Caption')\n");
    assert_eq!(img.len(), 1);
    assert!(img[0].message.contains("image title"));

    for clean in [
        "[site](https://example.com)\n",
        "![pic](a.png)\n",
        ":::code\n[site](https://example.com \"Example\")\n:::\n",
    ] {
        assert!(habits(clean).is_empty(), "{clean:?}");
    }
}

#[test]
fn autolinks_are_flagged_and_look_alikes_are_not() {
    for src in [
        "Visit <https://example.com> today.\n",
        "Or <http://example.com/a>.\n",
        "Email <ada@example.com>.\n",
    ] {
        let found = habits(src);
        assert_eq!(found.len(), 1, "{src:?}");
        assert!(found[0].message.contains("autolink"));
    }

    for clean in [
        "Use `Vec<T>` or `a < b`.\n",
        "Wait: a < b and c > d.\n",
        "`<https://example.com>`\n",
        "\\<https://example.com>\n",
    ] {
        assert!(habits(clean).is_empty(), "{clean:?}");
    }
}

#[test]
fn raw_html_is_flagged_and_generics_are_not() {
    for src in [
        "<div>hello</div>\n",
        "line<br/>next\n",
        "<!-- hidden -->\n",
        "<span class=\"x\">hi</span>\n",
    ] {
        let found = habits(src);
        assert!(!found.is_empty(), "{src:?}");
        assert!(found[0].message.contains("Raw HTML"));
    }

    for clean in [
        "Rust uses Vec<String> and Option<T>.\n",
        "`<div>` in code is fine.\n",
        "\\<div> escaped is fine.\n",
        "a < b\n",
    ] {
        assert!(habits(clean).is_empty(), "{clean:?}");
    }
}
