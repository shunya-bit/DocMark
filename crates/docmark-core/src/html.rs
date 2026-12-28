//! HTML renderer: turns a `Document` into safe, semantic HTML5.
//!
//! Safety rules (also written down in `spec/html.md`):
//! * Every piece of text and every attribute value is escaped.
//! * Links with unsafe schemes (`javascript:` and friends) are not emitted
//!   as links; only their label text appears.
//! * The renderer never writes raw HTML supplied by the document.
//! * Images are emitted only for allowed URLs; otherwise the alt text is shown.

use crate::ast::{Alignment, Block, CalloutKind, Document, Inline, MetaValue};
use crate::url::is_safe_url;

/// Options for [`render_html_with`].
#[derive(Debug, Clone, Default)]
pub struct HtmlOptions {
    /// `true`: a complete page (doctype, head, default stylesheet).
    /// `false`: only the body content, ready to embed in another page.
    pub standalone: bool,
}

/// Default stylesheet for standalone pages. It follows the reader's light
/// or dark setting.
pub const DEFAULT_CSS: &str = "\
:root { color-scheme: light dark; --fg: #1d2330; --bg: #ffffff; --muted: #5b6475; --line: #d9dde5; --code-bg: #f3f5f8; }
@media (prefers-color-scheme: dark) { :root { --fg: #e6e9f0; --bg: #14171f; --muted: #9aa3b5; --line: #2c3240; --code-bg: #1c212c; } }
body { margin: 0; background: var(--bg); color: var(--fg); font: 16px/1.65 system-ui, sans-serif; }
.dm-document { max-width: 46rem; margin: 0 auto; padding: 2rem 1.25rem 4rem; }
h1, h2, h3, h4, h5, h6 { line-height: 1.25; margin: 2rem 0 0.75rem; }
a { color: #2f6fed; }
hr { border: 0; border-top: 1px solid var(--line); margin: 2rem 0; }
.dm-task { list-style: none; margin-left: -1.25rem; }
.dm-task input { margin-right: 0.5rem; }
img { max-width: 100%; height: auto; }
blockquote { margin: 1.25rem 0; padding: 0.1rem 1rem; border-left: 4px solid var(--line); color: var(--muted); }
blockquote > :first-child { margin-top: 0.5rem; }
blockquote > :last-child { margin-bottom: 0.5rem; }
code { background: var(--code-bg); padding: 0.1em 0.35em; border-radius: 4px; font-size: 0.92em; }
.dm-code { margin: 1.25rem 0; border: 1px solid var(--line); border-radius: 8px; overflow: hidden; }
.dm-code figcaption { padding: 0.35rem 0.9rem; font: 0.8rem monospace; color: var(--muted); border-bottom: 1px solid var(--line); }
.dm-code pre { margin: 0; padding: 0.9rem; overflow-x: auto; background: var(--code-bg); }
.dm-code pre code { padding: 0; background: none; }
.dm-math { margin: 1.25rem 0; padding: 0.9rem; overflow-x: auto; background: var(--code-bg); border-radius: 8px; }
.dm-callout { margin: 1.25rem 0; padding: 0.75rem 1rem; border-left: 4px solid var(--c, #2f6fed); background: var(--code-bg); background: color-mix(in srgb, var(--c, #2f6fed) 10%, transparent); border-radius: 0 8px 8px 0; }
.dm-callout > :first-child { margin-top: 0; }
.dm-callout > :last-child { margin-bottom: 0; }
.dm-callout__title { font-weight: 700; }
.dm-callout--tip { --c: #1f9d63; }
.dm-callout--warning { --c: #d9930d; }
.dm-callout--danger { --c: #d6453d; }
.dm-table-wrap { overflow-x: auto; margin: 1.25rem 0; }
.dm-table { border-collapse: collapse; width: 100%; }
.dm-table th, .dm-table td { padding: 0.5rem 0.75rem; border: 1px solid var(--line); text-align: left; }
.dm-table .dm-align-center { text-align: center; }
.dm-table .dm-align-right { text-align: right; }
.dm-table th { background: var(--code-bg); }
.dm-columns { display: grid; grid-template-columns: repeat(var(--cols, 2), minmax(0, 1fr)); gap: 1.5rem; margin: 1.25rem 0; }
@media (max-width: 40rem) { .dm-columns { grid-template-columns: 1fr; } }
@media print { body { background: #fff; color: #000; } .dm-code, .dm-callout, .dm-table-wrap, blockquote, figure, img { break-inside: avoid; } .dm-code pre { overflow: visible; white-space: pre-wrap; } }
";

/// Render the body content only (no `<html>` wrapper).
pub fn render_html(doc: &Document) -> String {
    render_html_with(doc, &HtmlOptions::default())
}

/// Render with options, such as a complete standalone page.
pub fn render_html_with(doc: &Document, options: &HtmlOptions) -> String {
    let mut body = String::new();
    blocks(&mut body, &doc.blocks);
    if !options.standalone {
        return body;
    }

    // Page title and language come from `@meta`.
    let meta_text = |key: &str| match doc.meta.as_ref()?.entries.get(key)? {
        MetaValue::String(text) => Some(text.as_str()),
        _ => None,
    };
    let title = meta_text("title").unwrap_or("Untitled");
    // The language goes into an attribute, so accept only safe characters.
    let lang = meta_text("lang")
        .filter(|l| {
            !l.is_empty()
                && l.len() <= 35
                && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
        .unwrap_or("en");

    let mut page = String::new();
    page.push_str("<!DOCTYPE html>\n<html lang=\"");
    escape_into(&mut page, lang);
    page.push_str("\">\n<head>\n<meta charset=\"utf-8\">\n");
    page.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    // Defence in depth: even if something slipped through, the browser
    // would refuse to run scripts or load remote resources.
    page.push_str("<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src *; style-src 'unsafe-inline'\">\n");
    page.push_str("<title>");
    escape_into(&mut page, title);
    page.push_str("</title>\n<style>\n");
    page.push_str(DEFAULT_CSS);
    page.push_str("</style>\n</head>\n<body>\n<main class=\"dm-document\">\n");
    page.push_str(&body);
    page.push_str("</main>\n</body>\n</html>\n");
    page
}

/// Append `text` with HTML-special characters escaped and control characters
/// (C0 except tab, LF, CR, plus DEL) replaced with U+FFFD.
fn escape_into(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39"),
            '\u{0000}'..='\u{0008}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000E}'..='\u{001F}'
            | '\u{007F}' => out.push('\u{FFFD}'),
            _ => out.push(c),
        }
    }
}

fn blocks(out: &mut String, items: &[Block]) {
    for item in items {
        block(out, item);
    }
}

fn block(out: &mut String, item: &Block) {
    match item {
        Block::Heading {
            level, id, inlines, ..
        } => {
            // The parser guarantees 1 to 6; clamp anyway for hand-built trees.
            let level = (*level).clamp(1, 6);
            out.push_str(&format!("<h{level}"));
            if let Some(id) = id {
                out.push_str(" id=\"");
                escape_into(out, id);
                out.push('"');
            }
            out.push('>');
            inline_list(out, inlines);
            out.push_str(&format!("</h{level}>\n"));
        }
        Block::Paragraph { inlines, .. } => {
            out.push_str("<p>");
            inline_list(out, inlines);
            out.push_str("</p>\n");
        }
        Block::Code {
            lang,
            file,
            content,
            ..
        } => {
            out.push_str("<figure class=\"dm-code\">\n");
            if let Some(file) = file {
                out.push_str("<figcaption>");
                escape_into(out, file);
                out.push_str("</figcaption>\n");
            }
            out.push_str("<pre><code");
            // The language becomes a class name, so keep only safe characters.
            let class: String = lang
                .iter()
                .flat_map(|l| l.chars())
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '#'))
                .collect();
            if !class.is_empty() {
                out.push_str(" class=\"language-");
                escape_into(out, &class);
                out.push('"');
            }
            out.push('>');
            escape_into(out, content);
            out.push_str("</code></pre>\n</figure>\n");
        }
        Block::Math { content, .. } => {
            // Left as plain text; a page can add a maths library if wanted.
            out.push_str("<pre class=\"dm-math\">");
            escape_into(out, content);
            out.push_str("</pre>\n");
        }
        Block::Callout {
            kind,
            title,
            children,
            ..
        } => {
            let name = match kind {
                CalloutKind::Info => "info",
                CalloutKind::Tip => "tip",
                CalloutKind::Warning => "warning",
                CalloutKind::Danger => "danger",
            };
            out.push_str(&format!(
                "<aside class=\"dm-callout dm-callout--{name}\" role=\"note\">\n"
            ));
            if let Some(title) = title {
                out.push_str("<p class=\"dm-callout__title\">");
                escape_into(out, title);
                out.push_str("</p>\n");
            }
            blocks(out, children);
            out.push_str("</aside>\n");
        }
        Block::Quote { children, .. } => {
            out.push_str("<blockquote>\n");
            blocks(out, children);
            out.push_str("</blockquote>\n");
        }
        Block::Table {
            alignments,
            headers,
            rows,
            ..
        } => {
            out.push_str("<div class=\"dm-table-wrap\">\n<table class=\"dm-table\">\n");
            if !headers.is_empty() {
                out.push_str("<thead>\n");
                table_row(out, headers, "th", alignments);
                out.push_str("</thead>\n");
            }
            out.push_str("<tbody>\n");
            for row in rows {
                table_row(out, row, "td", alignments);
            }
            out.push_str("</tbody>\n</table>\n</div>\n");
        }
        Block::Columns { columns, .. } => {
            // `len()` is a number, so it is safe inside a style attribute.
            out.push_str(&format!(
                "<div class=\"dm-columns\" style=\"--cols: {}\">\n",
                columns.len()
            ));
            for column in columns {
                out.push_str("<div class=\"dm-column\">\n");
                blocks(out, column);
                out.push_str("</div>\n");
            }
            out.push_str("</div>\n");
        }
        Block::List { ordered, items, .. } => {
            let tag = if *ordered { "ol" } else { "ul" };
            out.push_str(&format!("<{tag}>\n"));
            for item in items {
                match item.checked {
                    // A task item: a read-only checkbox in front of the text.
                    Some(done) => {
                        out.push_str("<li class=\"dm-task\"><input type=\"checkbox\" disabled");
                        if done {
                            out.push_str(" checked");
                        }
                        out.push_str("> ");
                    }
                    None => out.push_str("<li>"),
                }
                // An item with several paragraphs shows all of them in <p>;
                // otherwise its own text stands without a wrapper (a tight list).
                let loose = item
                    .children
                    .iter()
                    .filter(|part| matches!(part, Block::Paragraph { .. }))
                    .count()
                    > 1;
                for (index, part) in item.children.iter().enumerate() {
                    match part {
                        Block::Paragraph { inlines, .. } if index == 0 && !loose => {
                            inline_list(out, inlines);
                        }
                        other => {
                            if !out.ends_with('\n') {
                                out.push('\n');
                            }
                            block(out, other);
                        }
                    }
                }
                out.push_str("</li>\n");
            }
            out.push_str(&format!("</{tag}>\n"));
        }
        Block::Rule { .. } => out.push_str("<hr>\n"),
    }
}

fn table_row(out: &mut String, cells: &[Vec<Inline>], tag: &str, alignments: &[Alignment]) {
    out.push_str("<tr>");
    for (index, cell) in cells.iter().enumerate() {
        out.push_str(&format!("<{tag}"));
        if tag == "th" {
            out.push_str(" scope=\"col\"");
        }
        // A fixed class name, never text from the document.
        match alignments.get(index) {
            Some(Alignment::Center) => out.push_str(" class=\"dm-align-center\""),
            Some(Alignment::Right) => out.push_str(" class=\"dm-align-right\""),
            _ => {}
        }
        out.push('>');
        inline_list(out, cell);
        out.push_str(&format!("</{tag}>"));
    }
    out.push_str("</tr>\n");
}

fn inline_list(out: &mut String, items: &[Inline]) {
    for item in items {
        inline(out, item);
    }
}

fn inline(out: &mut String, item: &Inline) {
    match item {
        Inline::Text { text, .. } => escape_into(out, text),
        Inline::Bold { children, .. } => wrap(out, "strong", children),
        Inline::Italic { children, .. } => wrap(out, "em", children),
        Inline::Strike { children, .. } => wrap(out, "del", children),
        Inline::Code { text, .. } => {
            out.push_str("<code>");
            escape_into(out, text);
            out.push_str("</code>");
        }
        Inline::Image { alt, url, .. } => {
            if is_safe_url(url) {
                out.push_str("<img src=\"");
                escape_into(out, url);
                out.push_str("\" alt=\"");
                escape_into(out, alt);
                out.push_str("\" loading=\"lazy\" referrerpolicy=\"no-referrer\">");
            } else {
                // Unsafe target: show the description as plain text.
                escape_into(out, alt);
            }
        }
        Inline::Link { label, url, .. } => {
            if is_safe_url(url) {
                out.push_str("<a href=\"");
                escape_into(out, url);
                out.push_str("\">");
                inline_list(out, label);
                out.push_str("</a>");
            } else {
                // Unsafe target: show the label as plain text, no link.
                inline_list(out, label);
            }
        }
    }
}

/// `<tag>` + the children + `</tag>`, for tags with no attributes.
fn wrap(out: &mut String, tag: &str, children: &[Inline]) {
    out.push_str(&format!("<{tag}>"));
    inline_list(out, children);
    out.push_str(&format!("</{tag}>"));
}
