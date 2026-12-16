//! DocMark core: source positions, diagnostics and the syntax tree.
//! The validator is still to come.

pub mod ast;
pub mod diagnostic;
pub mod inline;
pub mod lexer;
pub mod parser;
pub mod span;
pub mod validator;

// Re-export the common types so users can write `docmark_core::Document`.
pub use ast::{Block, CalloutKind, Document, Inline, MetaBlock, MetaValue};
pub use diagnostic::{Code, Diagnostic, Severity};
pub use inline::parse_inlines;
pub use lexer::{lex, Line, LineKind};
pub use parser::parse;
pub use span::{LineCol, LineIndex, Span};
pub use validator::validate;

/// Parser and validate in one step.
///
/// Returns the document plus every problem found, ordered by position.
/// The document is always usable, even when there are errors.
pub fn check(source: &str) -> (Document, Vec<Diagnostic>) {
    let (doc, mut diagnostics) = parse(source);
    diagnostics.extend(validate(&doc));
    // The sort is stable, so problem at one position keep their order.
    diagnostics.sort_by_key(|d| d.span.start);
    (doc, diagnostics)
}
