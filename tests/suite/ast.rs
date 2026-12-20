//! Syntax tree tests: JSON round-trips and the JSON shape.

use docmark_core::*;
use docmark_tests::{bold, code, image, italic, link, strike, text};
use std::collections::BTreeMap;

/// Helper: a list holding one plain-text inline.
fn words(s: &str) -> Vec<Inline> {
    vec![text(s)]
}

#[test]
fn every_node_survives_a_json_round_trip() {
    let span = Span::new(0, 1);
    let para = Block::Paragraph {
        inlines: vec![
            bold(words("b")),
            italic(words("i")),
            strike(words("s")),
            code("c"),
            link(words("l"), "#top"),
            image("a", "x.png"),
        ],
        span,
    };
    let entries = BTreeMap::from([
        ("title".to_string(), MetaValue::String("Demo".into())),
        ("version".to_string(), MetaValue::Number(1.5)),
        ("draft".to_string(), MetaValue::Bool(true)),
        ("tags".to_string(), MetaValue::List(vec!["a".into()])),
    ]);
    let item = |checked| ListItem {
        checked,
        children: vec![para.clone()],
        span,
    };
    let doc = Document {
        meta: Some(MetaBlock { entries, span }),
        blocks: vec![
            Block::Heading {
                level: 1,
                id: Some("top".into()),
                inlines: words("Hi"),
                span,
            },
            para.clone(),
            Block::Code {
                lang: Some("rust".into()),
                file: None,
                content: "x".into(),
                span,
            },
            Block::Math {
                content: "a^2".into(),
                span,
            },
            Block::Callout {
                kind: CalloutKind::Tip,
                title: None,
                children: vec![para.clone()],
                span,
            },
            Block::Table {
                alignments: vec![Alignment::Center],
                headers: vec![words("h")],
                rows: vec![vec![words("v")]],
                span,
            },
            Block::Quote {
                children: vec![para.clone()],
                span,
            },
            Block::Columns {
                columns: vec![vec![para.clone()], vec![]],
                span,
            },
            Block::List {
                ordered: true,
                items: vec![item(None), item(Some(false)), item(Some(true))],
                span,
            },
            Block::Rule { span },
        ],
    };

    // Write to JSON, read it back, and expect an identical tree.
    let json = serde_json::to_string(&doc).expect("serialize");
    let back: Document = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(doc, back);
}

#[test]
fn inline_nodes_have_the_documented_json_shape() {
    let span = Span::new(2, 5);
    let json = |inline: &Inline| serde_json::to_string(inline).unwrap();
    assert_eq!(
        json(&Inline::Text {
            text: "a".into(),
            span
        }),
        r#"{"type":"text","text":"a","span":{"start":2,"end":5}}"#
    );
    assert_eq!(
        json(&Inline::Image {
            alt: "a".into(),
            url: "x.png".into(),
            span
        }),
        r#"{"type":"image","alt":"a","url":"x.png","span":{"start":2,"end":5}}"#
    );
    assert_eq!(
        json(&Inline::Strike {
            children: vec![],
            span
        }),
        r#"{"type":"strike","children":[],"span":{"start":2,"end":5}}"#
    );
}

#[test]
fn block_nodes_have_the_documented_json_shape() {
    let span = Span::new(0, 1);
    let json = |block: &Block| serde_json::to_string(block).unwrap();
    assert_eq!(
        json(&Block::Quote {
            children: vec![],
            span
        }),
        r#"{"type":"quote","children":[],"span":{"start":0,"end":1}}"#
    );
    assert_eq!(
        json(&Block::Rule { span }),
        r#"{"type":"rule","span":{"start":0,"end":1}}"#
    );
    assert_eq!(
        serde_json::to_string(&Alignment::Center).unwrap(),
        r#""center""#
    );
    assert_eq!(
        serde_json::to_string(&CalloutKind::Warning).unwrap(),
        r#""warning""#
    );
    let item = ListItem {
        checked: Some(true),
        children: vec![],
        span,
    };
    assert_eq!(
        serde_json::to_string(&item).unwrap(),
        r#"{"checked":true,"children":[],"span":{"start":0,"end":1}}"#
    );
}

#[test]
fn json_written_before_alignments_and_tasks_still_loads() {
    let old = r#"{"type":"table","headers":[],"rows":[],"span":{"start":0,"end":1}}"#;
    let Block::Table { alignments, .. } = serde_json::from_str(old).unwrap() else {
        panic!("expected a table");
    };
    assert!(alignments.is_empty());

    let item: ListItem =
        serde_json::from_str(r#"{"children":[],"span":{"start":0,"end":1}}"#).unwrap();
    assert_eq!(item.checked, None);
}
