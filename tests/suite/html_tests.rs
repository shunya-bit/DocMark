//! HTML renderer tests: exact output, security and random input.
//!
//! Golden files: `tests/valid/NAME.dmk` is rendered (body only) and compared
//! with `tests/valid/NAME.html`. After an intended change to the output,
//! regenerate them with:  UPDATE_GOLDEN=1 cargo test --test html

use docmark_core::{check, is_safe_url, render_html, render_html_with, HtmlOptions, Severity};
use docmark_tests::{fixtures, random_source, Rng};
use std::fs;
use std::path::PathBuf;

/// Helper: body HTML for some source.
fn html(source: &str) -> String {
    render_html(&check(source).0)
}

/// Helper: a complete page for some source.
fn page(source: &str) -> String {
    render_html_with(&check(source).0, &HtmlOptions { standalone: true })
}

// ---------------------------------------------------------------------
// Golden files
// ---------------------------------------------------------------------

#[test]
fn golden_files_match() {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("valid");
    for (name, text) in fixtures("valid") {
        let path = dir.join(name.replace(".dmk", ".html"));
        let actual = html(&text);
        if update {
            fs::write(&path, &actual).expect("write golden file");
            continue;
        }
        let expected = fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("{name}: missing golden file {}", path.display()));
        // Tolerate Windows line endings if git converted the file.
        assert_eq!(actual, expected.replace("\r\n", "\n"), "{name} changed");
    }
}

// ---------------------------------------------------------------------
// Structure
// ---------------------------------------------------------------------

#[test]
fn headings_paragraphs_and_inline_formatting() {
    assert_eq!(
        html("## Hi {#a}\n\nSome **b** *i* `c` [l](#a)\n"),
        "<h2 id=\"a\">Hi</h2>\n<p>Some <strong>b</strong> <em>i</em> <code>c</code> <a href=\"#a\">l</a></p>\n"
    );
}

#[test]
fn lists_are_tight_and_nest() {
    assert_eq!(
        html("- a\n  1. b\n- c\n"),
        "<ul>\n<li>a\n<ol>\n<li>b</li>\n</ol>\n</li>\n<li>c</li>\n</ul>\n"
    );
}

#[test]
fn callouts_columns_tables_and_code() {
    let out = html(":::callout [type=\"danger\" title=\"Stop\"]\nx\n:::\n");
    assert!(out.contains("<aside class=\"dm-callout dm-callout--danger\" role=\"note\">"));
    assert!(out.contains("<p class=\"dm-callout__title\">Stop</p>"));

    let out = html("::::columns\na\n+++\nb\n+++\nc\n::::\n");
    assert!(out.contains("style=\"--cols: 3\""));
    assert_eq!(out.matches("class=\"dm-column\"").count(), 3);

    let out = html(":::table\n| H1 | H2 |\n| a | b |\n:::\n");
    assert!(out.contains("<th scope=\"col\">H1</th>"));
    assert!(out.contains("<td>b</td>"));

    let out = html(":::code [lang=\"c++\" file=\"a.cc\"]\nx < y\n:::\n");
    assert!(out.contains("<figcaption>a.cc</figcaption>"));
    assert!(out.contains("class=\"language-c++\""));
    assert!(out.contains("x &lt; y"));
}

#[test]
fn standalone_page_has_title_language_style_and_policy() {
    let out = page("@meta {\ntitle: \"My <Doc>\"\nlang: \"fr\"\n}\n\n# Hi\n");
    assert!(out.starts_with("<!DOCTYPE html>\n<html lang=\"fr\">"));
    assert!(out.contains("<title>My &lt;Doc&gt;</title>"));
    assert!(out.contains("Content-Security-Policy"));
    assert!(out.contains("<style>"));
    assert!(out.contains("<main class=\"dm-document\">\n<h1>Hi</h1>"));
    // Body-only output has no page wrapper.
    assert!(!html("# Hi\n").contains("<html"));
    // Defaults.
    assert!(page("x").contains("<title>Untitled</title>"));
    assert!(page("x").contains("<html lang=\"en\">"));
}

// ---------------------------------------------------------------------
// Security
// ---------------------------------------------------------------------

#[test]
fn hostile_text_is_escaped_in_every_place() {
    let evil = "<script>alert(1)</script>\\\"'&";
    // The same payload in every position where text can appear.
    let sources = [
        format!("# {evil}\n"),
        format!("{evil}\n"),
        format!("- {evil}\n"),
        format!("**{evil}**\n"),
        format!("`{evil}`\n"),
        format!("[{evil}](#x)\n"),
        format!(":::code\n{evil}\n:::\n"),
        format!(":::math\n{evil}\n:::\n"),
        format!(":::table\n| {evil} |\n| {evil} |\n:::\n"),
        format!(":::callout [type=\"tip\" title=\"{}\"]\nx\n:::\n", "<b>&"),
        format!(":::code [file=\"{}\"]\n:::\n", "<b onclick=x>"),
    ];
    for source in sources {
        let out = html(&source);
        assert!(!out.contains("<script"), "unescaped script from {source:?}");
        assert!(
            !out.contains("<b>") && !out.contains("<b "),
            "raw tag from {source:?}"
        );
    }
    // Quotes cannot break out of an attribute.
    let out = html("# T {#a-b}\n:::code [file=\"x\\\" onclick=\\\"y\"]\n:::\n");
    assert!(!out.contains("onclick=\"y"), "{out}");
}

#[test]
fn language_class_and_page_language_cannot_inject() {
    let out = html(":::code [lang=\"x\\\"><script>\"]\n:::\n");
    assert!(!out.contains("<script"), "{out}");
    let out = page("@meta {\nlang: \"en\\\"><script>\"\n}\n");
    assert!(out.contains("<html lang=\"en\">"), "{out}");
}

#[test]
fn unsafe_link_schemes_are_never_emitted() {
    let bad = [
        "javascript:alert(1)",
        "JaVaScRiPt:alert(1)",
        "java\tscript:alert(1)",
        "java\u{1}script:alert(1)",
        "\u{1}javascript:alert(1)",
        "data:text/html,<b>",
        "vbscript:x",
        "file:///etc/passwd",
        "ftp://example.com",
        ":x",
        // Network-path references point at another server.
        "//evil.com/x",
        "\\\\evil.com\\share",
        "/\\evil.com",
        "\\/evil.com",
        " //evil.com",
        "/\t/evil.com",
    ];
    for url in bad {
        assert!(!is_safe_url(url), "should be blocked: {url:?}");
    }
    let good = [
        "https://example.com/a?b=c#d",
        "HTTP://EXAMPLE.COM",
        "mailto:a@b.c",
        "#section",
        "/abs/path",
        "../up.html",
        "page.html",
        "?q=1",
        "/a//b",
        "a/b:c",
    ];
    for url in good {
        assert!(is_safe_url(url), "should be allowed: {url:?}");
    }

    // The same rule protects images.
    assert_eq!(html("![x](//evil.com/a.png)\n"), "<p>x</p>\n");

    // In the renderer: label kept as text, no link.
    let out = html("[click](javascript:alert(1))\n");
    assert_eq!(out, "<p>click</p>\n");
    // Entities cannot smuggle a scheme: the `&` itself is escaped.
    let out = html("[x](javascript&colon;alert(1))\n");
    assert!(!out.contains("javascript:"), "{out}");
}

#[test]
fn blocked_links_produce_a_warning_not_an_error() {
    let (_, problems) = check("[a](javascript:x)\n\n## [b](vbscript:y)\n");
    assert_eq!(problems.len(), 2);
    assert!(problems
        .iter()
        .all(|p| p.severity == Severity::Warning && p.code.to_string() == "DM040"));
    assert!(check("[a](https://ok.example)\n").1.is_empty());
}

/// Tags the renderer is allowed to produce.
const ALLOWED_TAGS: &[&str] = &[
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "p",
    "pre",
    "code",
    "figure",
    "figcaption",
    "aside",
    "table",
    "thead",
    "tbody",
    "tr",
    "th",
    "td",
    "div",
    "ul",
    "ol",
    "li",
    "strong",
    "em",
    "a",
    "blockquote",
    "img",
    "hr",
    "del",
    "input",
];

/// Every `<` in the output must start one of our own tags. Because all
/// document text is escaped, anything else means something leaked through.
fn assert_only_known_tags(html: &str, source: &str) {
    for (index, _) in html.match_indices('<') {
        let tag = html[index + 1..].trim_start_matches('/');
        let name: String = tag
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        assert!(
            ALLOWED_TAGS.contains(&name.as_str()),
            "unexpected tag <{name}> from {source:?}\n{html}"
        );
    }
    // No link or image may use a script-running scheme, however disguised.
    for attribute in ["href=\"", "src=\""] {
        for part in html.split(attribute).skip(1) {
            let value = part.split('"').next().unwrap_or("");
            let cleaned: String = value
                .chars()
                .filter(|c| !c.is_control() && !c.is_whitespace())
                .collect::<String>()
                .to_ascii_lowercase();
            for scheme in ["javascript:", "vbscript:", "data:", "file:"] {
                assert!(!cleaned.starts_with(scheme), "{value:?} from {source:?}");
            }
        }
    }
}

#[test]
fn random_documents_only_produce_known_tags_and_safe_links() {
    let mut rng = Rng::new(0xC0FF_EE12_3456_789A);
    for _ in 0..3_000 {
        let source = random_source(&mut rng);
        assert_only_known_tags(&html(&source), &source);
    }
}

#[test]
fn hostile_input_renders_without_crashing() {
    let big = [
        "[a](javascript:x)".repeat(20_000),
        ":::callout [type=\"tip\"]\n".repeat(50_000),
        "- x\n  - x\n".repeat(20_000),
    ];
    for source in &big {
        let _ = page(source);
    }
}

// ---------------------------------------------------------------------
// Quotes, images, alignment, accessibility
// ---------------------------------------------------------------------

#[test]
fn quotes_render_with_their_content() {
    assert_eq!(
        html("> # Title\n> text with **bold**\n>\n> - item\n"),
        "<blockquote>\n<h1>Title</h1>\n<p>text with <strong>bold</strong></p>\n<ul>\n<li>item</li>\n</ul>\n</blockquote>\n"
    );
    assert_eq!(
        html("> a\n> > b\n"),
        "<blockquote>\n<p>a</p>\n<blockquote>\n<p>b</p>\n</blockquote>\n</blockquote>\n"
    );
}

#[test]
fn images_render_only_for_safe_targets() {
    assert_eq!(
        html("![A \"cat\" & dog](pics/cat.png)\n"),
        "<p><img src=\"pics/cat.png\" alt=\"A &quot;cat&quot; &amp; dog\" loading=\"lazy\" referrerpolicy=\"no-referrer\"></p>\n"
    );
    // Unsafe targets fall back to the description as plain text.
    for url in [
        "javascript:alert(1)",
        "data:image/png;base64,AAAA",
        "JaVa\u{1}ScRiPt:x",
    ] {
        let out = html(&format!("![the alt]({url})\n"));
        assert_eq!(out, "<p>the alt</p>\n", "{url:?}");
    }
    // An image inside a link keeps both.
    let out = html("[![logo](a.png)](https://example.com)\n");
    assert!(
        out.contains("<a href=\"https://example.com\"><img src=\"a.png\""),
        "{out}"
    );
}

#[test]
fn table_alignment_uses_fixed_class_names() {
    let out = html(":::table\n| L | C | R | N |\n|:--|:-:|--:|---|\n| 1 | 2 | 3 | 4 |\n:::\n");
    assert!(out.contains("<th scope=\"col\">L</th>"), "{out}");
    assert!(
        out.contains("<th scope=\"col\" class=\"dm-align-center\">C</th>"),
        "{out}"
    );
    assert!(out.contains("<td class=\"dm-align-right\">3</td>"), "{out}");
    assert!(out.contains("<td>4</td>"), "{out}");
}

#[test]
fn standalone_policy_allows_images_but_nothing_else() {
    let out = page("x");
    assert!(
        out.contains("content=\"default-src 'none'; img-src *; style-src 'unsafe-inline'\""),
        "{out}"
    );
}

#[test]
fn control_characters_are_replaced_with_replacement_char() {
    let source = "a\u{0000}b\u{001b}c\u{007f}d\t e\n";
    let (doc, _) = docmark_core::check(source);
    let html = docmark_core::render_html(&doc);
    assert!(
        html.contains("a\u{FFFD}b\u{FFFD}c\u{FFFD}d\t e"),
        "{html:?}"
    );
    assert!(!html.contains('\u{0000}'));
    assert!(!html.contains('\u{001b}'));
    assert!(!html.contains('\u{007f}'));
}
