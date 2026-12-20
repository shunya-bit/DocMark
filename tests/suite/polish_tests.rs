//! Tests for the small improvements made alongside the CLI:
//! Markdown-style table separator rows, "did you mean" hints, and the
//! error-code registry used by `docmark explain`.

use docmark_core::{check, parse, Block, Code, Inline};
use std::fs;

// ---------------------------------------------------------------------
// Table separator rows
// ---------------------------------------------------------------------

/// Helper: the rows of the first table, as plain strings.
fn table_rows(source: &str) -> Vec<Vec<String>> {
    let Block::Table { rows, .. } = &parse(source).0.blocks[0] else {
        panic!("expected a table");
    };
    rows.iter()
        .map(|row| {
            row.iter()
                .map(|cell| match cell.first() {
                    Some(Inline::Text { text, .. }) => text.clone(),
                    _ => String::new(),
                })
                .collect()
        })
        .collect()
}

#[test]
fn markdown_separator_row_is_skipped() {
    for separator in ["|---|---|", "| --- | --- |", "|:---|---:|", "|:---:|:-:|"] {
        let source = format!(":::table\n| a | b |\n{separator}\n| 1 | 2 |\n:::\n");
        assert!(check(&source).1.is_empty(), "{separator}");
        assert_eq!(table_rows(&source), [["1", "2"]], "{separator}");
    }
}

#[test]
fn separator_look_alikes_stay_data() {
    // Not directly after the header: it is real data.
    let source = ":::table\n| a | b |\n| 1 | 2 |\n|---|---|\n:::\n";
    assert_eq!(table_rows(source).len(), 2);
    // Wrong number of cells: still reported.
    let codes: Vec<Code> = check(":::table\n| a | b |\n|---|\n:::\n")
        .1
        .iter()
        .map(|d| d.code)
        .collect();
    assert_eq!(codes, [Code::DM030]);
    // Text with a dash is not a separator.
    assert_eq!(
        table_rows(":::table\n| a | b |\n| - x | -- |\n:::\n").len(),
        1
    );
}

// ---------------------------------------------------------------------
// "Did you mean?"
// ---------------------------------------------------------------------

/// Helper: the DM002 message for some source.
fn unknown_block_message(source: &str) -> String {
    let problems = parse(source).1;
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert_eq!(problems[0].code, Code::DM002);
    problems[0].message.clone()
}

#[test]
fn unknown_block_types_suggest_a_close_match() {
    for (typed, wanted) in [
        ("Code", "code"),
        ("CALLOUT", "callout"),
        ("colums", "columns"),
        ("calout", "callout"),
        ("tabel", "table"),
        ("mat", "math"),
    ] {
        let message = unknown_block_message(&format!(":::{typed}\nx\n:::\n"));
        assert!(
            message.contains(&format!("did you mean `{wanted}`?")),
            "{typed}: {message}"
        );
    }
}

#[test]
fn far_off_names_get_no_suggestion() {
    let message = unknown_block_message(":::poem\nx\n:::\n");
    assert_eq!(message, "Unknown block type `poem`");
}

// ---------------------------------------------------------------------
// Error-code registry
// ---------------------------------------------------------------------

#[test]
fn every_code_is_documented_in_errors_md() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../spec/errors.md");
    let text = fs::read_to_string(path).expect("spec/errors.md");
    // Table rows look like: | DM010 | Unclosed ... |
    let listed: Vec<&str> = text
        .lines()
        .filter_map(|line| line.strip_prefix("| DM"))
        .map(|rest| &rest[..3])
        .collect();
    for name in &listed {
        let full = format!("DM{name}");
        assert!(
            Code::from_name(&full).is_some(),
            "{full} is in errors.md but not in Code::ALL"
        );
    }
    assert_eq!(
        listed.len(),
        Code::ALL.len(),
        "errors.md and Code::ALL list different codes"
    );
}

#[test]
fn every_code_has_text_and_round_trips() {
    for code in Code::ALL {
        assert!(!code.title().is_empty());
        assert!(
            code.explanation().contains("Fix:"),
            "{code} needs a fix hint"
        );
        assert_eq!(Code::from_name(&code.to_string()), Some(code));
        assert_eq!(
            Code::from_name(&code.to_string().to_lowercase()),
            Some(code)
        );
    }
    assert_eq!(Code::from_name("DM999"), None);
    assert_eq!(Code::from_name(""), None);
}
