//! Syntax tree tests: JSON round-trips and the JSON shape.

use docmark_core::*;
use std::collections::BTreeMap;

/// Helper: a list holding one plain-text inline.
fn text(s: &str) -> Vec<Inline> {
    vec![Inline::Text(s.to_string())]
}

#[test]
fn every_node_survives_a_json_round_trip() {
    let span = Span::new(0, 1);
    let para = Block::Paragraph {
        inlines: vec![
            Inline::Bold(text("b")),
            Inline::Italic(text("i")),
            Inline::Code("c".into()),
            Inline::Link {
                label: text("l"),
                url: "#top".into(),
            },
        ],
        span,
    };
    let entries = BTreeMap::from([
        ("title".to_string(), MetaValue::String("Demo".into())),
        ("version".to_string(), MetaValue::Number(1.5)),
        ("draft".to_string(), MetaValue::Bool(true)),
        ("tags".to_string(), MetaValue::List(vec!["a".into()])),
    ]);
    let doc = Document {
        meta: Some(MetaBlock { entries, span }),
        blocks: vec![
            Block::Heading {
                level: 1,
                id: Some("top".into()),
                inlines: text("Hi"),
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
                headers: vec![text("h")],
                rows: vec![vec![text("v")]],
                span,
            },
            Block::Columns {
                columns: vec![vec![para.clone()], vec![]],
                span,
            },
            Block::List {
                ordered: true,
                items: vec![vec![para]],
                span,
            },
        ],
    };

    // Write to JSON, read it back, and expect an identical tree.
    let json = serde_json::to_string(&doc).expect("serialize");
    let back: Document = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(doc, back);
}

#[test]
fn json_shape_is_stable() {
    // Other tools will read this JSON, so a change here must be deliberate.
    let json = serde_json::to_string(&Inline::Text("a".into())).unwrap();
    assert_eq!(json, r#"{"type":"text","value":"a"}"#);
    let kind = serde_json::to_string(&CalloutKind::Warning).unwrap();
    assert_eq!(kind, r#""warning""#);
}
