//! DocMark core: source positions, diagnostics and the syntax tree.
//! The lexer, parser and validator are added in Milestone 2.

pub mod ast;
pub mod diagnostic;
pub mod span;

// Re-export the common types so users can write `docmark_core::Document`.
pub use ast::{Block, CalloutKind, Document, Inline, MetaBlock, MetaValue};
pub use diagnostic::{Code, Diagnostic, Severity};
pub use span::{LineCol, LineIndex, Span};
