//! Validator: checks that apply to the whole document.
//!
//! The parser already reports mistakes it can see in one place (bad
//! tables, unknown callout types, ...). This stage reports mistakes that
//! need the full tree: two headings sharing one id, a link or image the
//! HTML renderer will refuse to emit (reported at the exact link), or a
//! block with nothing in it.

use crate::ast::{Block, Document, Inline};
use crate::diagnostic::{Code, Diagnostic};
use crate::span::Span;
use crate::url::is_safe_url;
use std::collections::HashSet;

/// Look for problems in a parsed document.
pub fn validate(doc: &Document) -> Vec<Diagnostic> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    visit(&doc.blocks, &mut seen, &mut found);
    found
}

/// Walk the blocks in document order, including nested ones.
/// `seen` holds every heading id met so far.
fn visit<'a>(blocks: &'a [Block], seen: &mut HashSet<&'a str>, found: &mut Vec<Diagnostic>) {
    for block in blocks {
        match block {
            Block::Heading {
                id, inlines, span, ..
            } => {
                // `insert` returns false when the id was already there.
                if let Some(id) = id.as_deref().filter(|id| !seen.insert(id)) {
                    let message = format!("Duplicate heading id `{id}`");
                    found.push(Diagnostic::error(Code::DM020, message, *span));
                }
                visit_inlines(inlines, found);
            }
            Block::Paragraph { inlines, .. } => visit_inlines(inlines, found),
            Block::Table { headers, rows, .. } => {
                for cell in headers.iter().chain(rows.iter().flatten()) {
                    visit_inlines(cell, found);
                }
            }
            // Headings and links can hide inside containers, so look there too.
            Block::Callout { children, span, .. } => {
                if children.is_empty() {
                    empty(found, "This callout has no content", *span);
                }
                visit(children, seen, found);
            }
            Block::Quote { children, span } => {
                if children.is_empty() {
                    empty(found, "This quote has no content", *span);
                }
                visit(children, seen, found);
            }
            Block::Columns { columns, span } => {
                if columns.iter().any(Vec::is_empty) {
                    empty(found, "This columns block has an empty column", *span);
                }
                for column in columns {
                    visit(column, seen, found);
                }
            }
            Block::List { items, .. } => {
                for item in items {
                    visit(&item.children, seen, found);
                }
            }
            Block::Code { .. } | Block::Math { .. } | Block::Rule { .. } => {}
        }
    }
}

fn empty(found: &mut Vec<Diagnostic>, message: &str, span: Span) {
    found.push(Diagnostic::warning(Code::DM050, message, span));
}

/// Warn about links and images the renderer will not emit. Each warning
/// points at the exact link or image.
fn visit_inlines(inlines: &[Inline], found: &mut Vec<Diagnostic>) {
    for inline in inlines {
        match inline {
            Inline::Link { label, url, span } => {
                blocked(found, "link", url, *span);
                visit_inlines(label, found);
            }
            Inline::Image { url, span, .. } => blocked(found, "image", url, *span),
            Inline::Bold { children, .. }
            | Inline::Italic { children, .. }
            | Inline::Strike { children, .. } => visit_inlines(children, found),
            Inline::Text { .. } | Inline::Code { .. } => {}
        }
    }
}

fn blocked(found: &mut Vec<Diagnostic>, what: &str, url: &str, span: Span) {
    if !is_safe_url(url) {
        // Keep the message short even for a huge URL.
        let shown: String = url.chars().take(40).collect();
        let noun = if what == "image" {
            "an image"
        } else {
            "a link"
        };
        let message = format!("Blocked {what} target `{shown}`: it will not be rendered as {noun}");
        found.push(Diagnostic::warning(Code::DM040, message, span));
    }
}
