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
        version: SCHEMA_VERSION,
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

#[test]
fn document_includes_stable_schema_version_first() {
    let doc = Document {
        version: SCHEMA_VERSION,
        meta: None,
        blocks: vec![],
    };
    assert_eq!(SCHEMA_VERSION, 1);
    let json = serde_json::to_string(&doc).expect("serialize");
    assert_eq!(json, r#"{"version":1,"meta":null,"blocks":[]}"#);
}

#[test]
fn older_document_json_without_version_defaults_to_v1() {
    let old = r#"{"meta":null,"blocks":[]}"#;
    let doc: Document = serde_json::from_str(old).expect("deserialize legacy document");
    assert_eq!(doc.version, 1);
    assert_eq!(doc.meta, None);
    assert!(doc.blocks.is_empty());

    // An explicit version must not be overwritten by the default.
    let future = r#"{"version":2,"meta":null,"blocks":[]}"#;
    let future_doc: Document = serde_json::from_str(future).expect("deserialize explicit version");
    assert_eq!(future_doc.version, 2);

    // A non-integer version must be rejected.
    let bad = r#"{"version":"one","meta":null,"blocks":[]}"#;
    assert!(serde_json::from_str::<Document>(bad).is_err());
}

#[test]
fn frozen_node_type_names_stay_stable() {
    let span = Span::new(0, 1);
    let block_types: Vec<String> = [
        Block::Heading {
            level: 1,
            id: None,
            inlines: vec![],
            span,
        },
        Block::Paragraph {
            inlines: vec![],
            span,
        },
        Block::Code {
            lang: None,
            file: None,
            content: String::new(),
            span,
        },
        Block::Math {
            content: String::new(),
            span,
        },
        Block::Callout {
            kind: CalloutKind::Info,
            title: None,
            children: vec![],
            span,
        },
        Block::Quote {
            children: vec![],
            span,
        },
        Block::Table {
            alignments: vec![],
            headers: vec![],
            rows: vec![],
            span,
        },
        Block::Columns {
            columns: vec![],
            span,
        },
        Block::List {
            ordered: false,
            items: vec![],
            span,
        },
        Block::Rule { span },
    ]
    .iter()
    .map(|b| {
        serde_json::to_value(b).unwrap()["type"]
            .as_str()
            .unwrap()
            .to_string()
    })
    .collect();
    assert_eq!(
        block_types,
        vec![
            "heading",
            "paragraph",
            "code",
            "math",
            "callout",
            "quote",
            "table",
            "columns",
            "list",
            "rule",
        ]
    );

    let inline_types: Vec<String> = [
        Inline::Text {
            text: String::new(),
            span,
        },
        Inline::Bold {
            children: vec![],
            span,
        },
        Inline::Italic {
            children: vec![],
            span,
        },
        Inline::Strike {
            children: vec![],
            span,
        },
        Inline::Code {
            text: String::new(),
            span,
        },
        Inline::Link {
            label: vec![],
            url: String::new(),
            span,
        },
        Inline::Image {
            alt: String::new(),
            url: String::new(),
            span,
        },
    ]
    .iter()
    .map(|i| {
        serde_json::to_value(i).unwrap()["type"]
            .as_str()
            .unwrap()
            .to_string()
    })
    .collect();
    assert_eq!(
        inline_types,
        vec!["text", "bold", "italic", "strike", "code", "link", "image"]
    );

    // Unknown node types must fail to deserialize.
    let unknown_block = r#"{"type":"widget","span":{"start":0,"end":1}}"#;
    assert!(serde_json::from_str::<Block>(unknown_block).is_err());
    let unknown_inline = r#"{"type":"blink","span":{"start":0,"end":1}}"#;
    assert!(serde_json::from_str::<Inline>(unknown_inline).is_err());
}
