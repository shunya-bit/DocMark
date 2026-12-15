//! Inline parser tests.

use docmark_core::{parse, parse_inlines, Block, Inline};

// Short helpers to build the expected nodes.
fn t(s: &str) -> Inline {
    Inline::Text(s.to_string())
}
fn b(inner: Vec<Inline>) -> Inline {
    Inline::Bold(inner)
}
fn i(inner: Vec<Inline>) -> Inline {
    Inline::Italic(inner)
}
fn link(label: Vec<Inline>, url: &str) -> Inline {
    Inline::Link {
        label,
        url: url.to_string(),
    }
}

#[test]
fn bold_and_italic_can_nest() {
    assert_eq!(
        parse_inlines("a **b *c* d** e"),
        [t("a "), b(vec![t("b "), i(vec![t("c")]), t(" d")]), t(" e")]
    );
    assert_eq!(parse_inlines("***x***"), [b(vec![i(vec![t("x")])])]);
    assert_eq!(
        parse_inlines("**a *b***"),
        [b(vec![t("a "), i(vec![t("b")])])]
    );
}

#[test]
fn code_is_never_formatted() {
    assert_eq!(
        parse_inlines("`**x**` y"),
        [Inline::Code("**x**".into()), t(" y")]
    );
}

#[test]
fn links() {
    assert_eq!(
        parse_inlines("[**go**](a_(b).html)"),
        [link(vec![b(vec![t("go")])], "a_(b).html")]
    );
    // A link inside brackets: only the inner one is a link.
    assert_eq!(
        parse_inlines("[x [y](u)](v)"),
        [t("[x "), link(vec![t("y")], "u"), t("](v)")]
    );
    assert_eq!(parse_inlines("[no] (link)"), [t("[no] (link)")]);
}

#[test]
fn escapes_and_unmatched_markers_stay_text() {
    assert_eq!(parse_inlines(r"\*not\* C:\dir"), [t(r"*not* C:\dir")]);
    for s in ["2 * 3 * 4", "**open", "a ` b", "[open", "****", "é*", "\\"] {
        assert_eq!(parse_inlines(s), [t(s)], "input: {s}");
    }
}

#[test]
fn block_parser_uses_inline_parser() {
    let (doc, _) = parse("# A **bold** title");
    let Block::Heading { inlines, .. } = &doc.blocks[0] else {
        panic!("expected a heading");
    };
    assert_eq!(inlines[1], b(vec![t("bold")]));
}

#[test]
fn hostile_input_is_safe() {
    let deep = "*a ".repeat(20_000) + &"b* ".repeat(20_000);
    for s in [deep, "[".repeat(100_000), "[a](".repeat(50_000)] {
        parse_inlines(&s);
    }
}
