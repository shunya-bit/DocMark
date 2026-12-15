//! DocMark core: source positions, diagnostics and the syntax tree.
//! The validator is still to come.

pub mod ast;
pub mod diagnostic;
pub mod inline;
pub mod lexer;
pub mod parser;
pub mod span;

// Re-export the common types so users can write `docmark_core::Document`.
pub use ast::{Block, CalloutKind, Document, Inline, MetaBlock, MetaValue};
pub use diagnostic::{Code, Diagnostic, Severity};
pub use inline::parse_inlines;
pub use lexer::{lex, Line, LineKind};
pub use parser::parse;
pub use span::{LineCol, LineIndex, Span};
