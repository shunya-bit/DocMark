//! Lexer tests: each kind of line, plus input designed to break it.

use docmark_core::{lex, Line, LineKind, Span};

/// Helper: the source text covered by a span.
fn slice(source: &str, span: Span) -> &str {
    &source[span.start as usize..span.end as usize]
}

/// Helper: lex a single line.
fn one(source: &str) -> LineKind {
    lex(source)[0].kind
}

#[test]
fn heading_with_and_without_id() {
    let src = "## Héllo world {#intro}";
    let LineKind::Heading { level, text, id } = one(src) else {
        panic!("not a heading");
    };
    assert_eq!(level, 2);
    assert_eq!(slice(src, text), "Héllo world");
    assert_eq!(id.map(|s| slice(src, s)), Some("intro"));
    assert!(matches!(one("# Plain"), LineKind::Heading { id: None, .. }));
    assert_eq!(one("#hashtag"), LineKind::Text);
    assert_eq!(one("####### seven"), LineKind::Text);
}

#[test]
fn fences() {
    let src = r#"::::callout [type="info"]"#;
    let LineKind::FenceOpen {
        colons,
        name,
        attrs,
    } = one(src)
    else {
        panic!("not a fence");
    };
    assert_eq!(colons, 4);
    assert_eq!(slice(src, name), "callout");
    assert_eq!(slice(src, attrs), r#"[type="info"]"#);
    assert_eq!(one(":::  "), LineKind::FenceClose { colons: 3 });
    assert_eq!(one(":: two"), LineKind::Text);
}

#[test]
fn list_items() {
    let src = "  12. twelve";
    let line: Line = lex(src)[0];
    assert_eq!(line.indent, 2);
    let LineKind::ListItem { ordered, text } = line.kind else {
        panic!("not a list item");
    };
    assert!(ordered);
    assert_eq!(slice(src, text), "twelve");
    // Bold text at the start of a line is not a bullet.
    assert_eq!(one("**bold**"), LineKind::Text);
}

#[test]
fn sample_file_lexes_as_expected() {
    let src = include_str!("../valid/sample.dmk");
    let kinds: Vec<LineKind> = lex(src).iter().map(|l| l.kind).collect();
    assert_eq!(kinds[0], LineKind::MetaStart);
    assert_eq!(kinds[3], LineKind::Blank);
    assert!(kinds.contains(&LineKind::ColumnBreak));
    assert_eq!(kinds.last(), Some(&LineKind::FenceClose { colons: 4 }));
}

#[test]
fn windows_line_endings_and_bom() {
    let src = "\u{feff}# A\r\n:::\r\n";
    let lines = lex(src);
    assert_eq!(lines.len(), 2);
    assert_eq!(slice(src, lines[0].span), "# A");
    assert_eq!(lines[1].kind, LineKind::FenceClose { colons: 3 });
}

#[test]
fn odd_input_never_panics() {
    for src in [
        "", "\n", "\r", "#", "# {#}", "# {#a}", "- ", "1.", ":::é", "  é", "\u{feff}",
    ] {
        for line in lex(src) {
            // Slicing panics if a span splits a character.
            let _ = slice(src, line.span);
        }
    }
}
