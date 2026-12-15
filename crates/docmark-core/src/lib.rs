//! DocMark core: source positions, diagnostics and the syntax tree.
//! The parser and validator come next in Milestone 2.

pub mod ast;
pub mod diagnostic;
pub mod lexer;
pub mod parser;
pub mod span;

// Re-export the common types so users can write `docmark_core::Document`.
pub use ast::{Block, CalloutKind, Document, Inline, MetaBlock, MetaValue};
pub use diagnostic::{Code, Diagnostic, Severity};
pub use lexer::{lex, Line, LineKind};
pub use parser::parse;
pub use span::{LineCol, LineIndex, Span};
