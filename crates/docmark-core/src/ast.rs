//! The syntax tree. Every emitter (HTML, JSON, formatter) reads these types.

use crate::span::Span;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Root of the tree: one `.dm` file becomes one `Document`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    /// The optional `@meta { ... }` header.
    pub meta: Option<MetaBlock>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetaBlock {
    /// BTreeMap keeps key order stable, so snapshots do not flicker.
    pub entries: BTreeMap<String, MetaValue>,
    pub span: Span,
}

/// `untagged` writes plain JSON values: "a", 1.0, true, ["x"].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MetaValue {
    String(String),
    Number(f64),
    Bool(bool),
    List(Vec<String>),
}

/// Block-level content (things that start on their own line).
/// In JSON each variant carries a "type" field, e.g. "type": "heading".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Heading {
        level: u8, // 1 to 6
        id: Option<String>,
        inlines: Vec<Inline>,
        span: Span,
    },
    Paragraph {
        inlines: Vec<Inline>,
        span: Span,
    },
    /// Raw content: inline formatting is never applied.
    Code {
        lang: Option<String>,
        file: Option<String>,
        content: String,
        span: Span,
    },
    /// Raw content, like `Code`.
    Math {
        content: String,
        span: Span,
    },
    Callout {
        kind: CalloutKind,
        title: Option<String>,
        children: Vec<Block>,
        span: Span,
    },
    Table {
        // row -> cell -> inlines; headers allow formatting like body cells.
        headers: Vec<Vec<Inline>>,
        rows: Vec<Vec<Vec<Inline>>>,
        span: Span,
    },
    Columns {
        // One Vec<Block> per column; the column count is `columns.len()`.
        columns: Vec<Vec<Block>>,
        span: Span,
    },
    List {
        ordered: bool,
        // Each item holds blocks, which allows nested lists.
        items: Vec<Vec<Block>>,
        span: Span,
    },
}

/// The only callout styles allowed. Written in lowercase in JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CalloutKind {
    Info,
    Tip,
    Warning,
    Danger,
}

/// `content` is required: serde cannot put a `type` tag directly inside
/// a bare string or array, so the payload gets its own field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Inline {
    Text(String),
    Bold(Vec<Inline>),
    Italic(Vec<Inline>),
    Code(String),
    /// The HTML emitter (Milestone 3) must reject unsafe URL schemes.
    Link {
        label: Vec<Inline>,
        url: String,
    },
}
