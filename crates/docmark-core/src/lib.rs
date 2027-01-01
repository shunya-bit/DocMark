//! DocMark core: parse `.dmk` text, validate it and render it as HTML.
//!
//! Most users need only two calls: [`check`] to parse and validate, then
//! [`render_html_with`] to produce a page.

#![warn(missing_docs)]

pub mod ast;
pub mod diagnostic;
pub mod format;
pub mod habits;
pub mod html;
pub mod import;
pub mod inline;
pub mod lexer;
pub mod parser;
pub mod span;
pub mod url;
pub mod validator;

// Re-export the common types so users can write `docmark_core::Document`.
pub use ast::{
    Alignment, Block, CalloutKind, Document, Inline, ListItem, MetaBlock, MetaValue, SCHEMA_VERSION,
};
pub use diagnostic::{Code, Diagnostic, Severity};
pub use format::format_docmark;
pub use habits::find_markdown_habits;
pub use html::{render_html, render_html_with, HtmlOptions};
pub use import::import_markdown;
pub use inline::parse_inlines;
pub use lexer::{lex, Line, LineKind};
pub use parser::{check_source_len, parse, try_parse, SourceTooLarge, MAX_SOURCE_BYTES};
pub use span::{LineCol, LineIndex, Span};
pub use url::is_safe_url;
pub use validator::validate;

/// Parse and validate in one step (including the Markdown-habit warnings).
///
/// Returns the document plus every problem found, ordered by position.
/// The document is always usable, even when there are errors.
pub fn check(source: &str) -> (Document, Vec<Diagnostic>) {
    let (doc, mut diagnostics) = parse(source);
    diagnostics.extend(validate(&doc));
    diagnostics.extend(find_markdown_habits(source, &doc));
    // The sort is stable, so problems at one position keep their order.
    diagnostics.sort_by_key(|d| d.span.start);
    (doc, diagnostics)
}
