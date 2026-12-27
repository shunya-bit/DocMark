//! Block parser tests: correct documents and broken ones.

use docmark_core::{parse, Block, CalloutKind, Code, MetaValue};
use docmark_tests::{strip, text};

/// Helper: just the error codes for some source.
fn codes(source: &str) -> Vec<Code> {
    parse(source).1.iter().map(|d| d.code).collect()
}

#[test]
fn sample_file_parses_cleanly() {
    let (doc, errors) = parse(include_str!("../valid/sample.dmk"));
    assert!(errors.is_empty(), "{errors:?}");
    let meta = doc.meta.expect("meta");
    assert_eq!(meta.entries["title"], MetaValue::String("Demo".into()));
    assert!(matches!(doc.blocks[0], Block::Heading { level: 1, .. }));

    let Block::List { items, .. } = &doc.blocks[1] else {
        panic!("expected a list");
    };
    assert_eq!(items[0].children.len(), 2, "paragraph plus nested list");

    let Block::Columns { columns, .. } = &doc.blocks[2] else {
        panic!("expected columns");
    };
    assert_eq!(columns.len(), 2);
    assert!(matches!(
        columns[1][0],
        Block::Callout {
            kind: CalloutKind::Tip,
            ..
        }
    ));
}

#[test]
fn code_is_kept_raw_and_long_fences_wrap_short_ones() {
    let (doc, errors) = parse("::::code [lang=\"dm\"]\n# no\n:::\n::::\n");
    assert!(errors.is_empty());
    let Block::Code { lang, content, .. } = &doc.blocks[0] else {
        panic!("expected code");
    };
    assert_eq!(lang.as_deref(), Some("dm"));
    assert_eq!(content, "# no\n:::");
}

#[test]
fn tables_allow_escaped_pipes_and_report_bad_rows() {
    let (doc, errors) = parse(":::table\n| a | b |\n| x \\| y | z |\n| one |\n:::\n");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, Code::DM030);
    let Block::Table { rows, .. } = &doc.blocks[0] else {
        panic!("expected a table");
    };
    assert_eq!(strip(&rows[0][0]), vec![text("x | y")]);
}

#[test]
fn each_mistake_has_its_code() {
    assert_eq!(codes(":::code\nx"), [Code::DM010]);
    assert_eq!(codes(":::"), [Code::DM011]);
    assert_eq!(codes("hi\n@meta {\n}"), [Code::DM001]);
    assert_eq!(codes("@meta {\nbad\n}"), [Code::DM004]);
    assert_eq!(codes(":::nope\nx\n:::"), [Code::DM002]);
    assert_eq!(codes(":::callout\nx\n:::"), [Code::DM031]);
    assert_eq!(codes(":::math [oops]\n:::"), [Code::DM003]);
}

#[test]
fn parsing_continues_after_an_unclosed_block() {
    let source = "::::columns\n:::callout [type=\"info\"]\ntext\n::::\n\n# After";
    let (doc, errors) = parse(source);
    // Only the callout is unclosed, and the error points at its opener.
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].span.start, 12);
    assert!(matches!(doc.blocks[1], Block::Heading { .. }));
}

#[test]
fn hostile_input_does_not_crash() {
    let deep = ":::columns\n".repeat(5_000);
    assert!(codes(&deep).contains(&Code::DM012));
    let lists: String = (0..500).map(|i| "  ".repeat(i) + "- x\n").collect();
    parse(&lists);
    for source in ["", "+++", "@meta {", ":::table\n|", "- a\n+++\n:::é"] {
        parse(source);
    }
}
