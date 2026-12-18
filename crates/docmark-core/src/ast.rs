//! The syntax tree. Every output (HTML, JSON, ...) reads these types.
//!
//! In JSON, enums carry a `"type"` field (`"heading"`, `"bold"`, ...) and
//! every block has a byte-offset `"span"`.

use crate::span::Span;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Root of the tree: one `.dm` file becomes one `Document`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    /// The optional `@meta { ... }` header.
    pub meta: Option<MetaBlock>,
    /// Everything after the header, in order.
    pub blocks: Vec<Block>,
}

/// The `@meta { ... }` header: named values such as `title`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MetaBlock {
    /// BTreeMap keeps key order stable, so snapshots do not flicker.
    pub entries: BTreeMap<String, MetaValue>,
    /// Where the whole header sits in the source.
    pub span: Span,
}

/// A value in `@meta`. `untagged` writes plain JSON values:
/// `"a"`, `1.0`, `true`, `["x"]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MetaValue {
    /// `"text"`
    String(String),
    /// `1.5` (always finite)
    Number(f64),
    /// `true` or `false`
    Bool(bool),
    /// `["a", "b"]`
    List(Vec<String>),
}

/// Block-level content (things that start on their own line).
/// In JSON each variant carries a "type" field, e.g. "type": "heading".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    /// `# Title {#id}`
    Heading {
        /// 1 to 6.
        level: u8,
        /// The custom `{#id}`, if any.
        id: Option<String>,
        /// The title text.
        inlines: Vec<Inline>,
        /// Position of the heading line.
        span: Span,
    },
    /// A run of text lines.
    Paragraph {
        /// The text, with its inline formatting.
        inlines: Vec<Inline>,
        /// Position of the paragraph.
        span: Span,
    },
    /// `:::code`. Raw content: inline formatting is never applied.
    Code {
        /// The `lang` attribute.
        lang: Option<String>,
        /// The `file` attribute (a caption).
        file: Option<String>,
        /// The code, exactly as written.
        content: String,
        /// Position of the whole block.
        span: Span,
    },
    /// `:::math`. Raw content, like `Code`.
    Math {
        /// The formula, exactly as written.
        content: String,
        /// Position of the whole block.
        span: Span,
    },
    /// `:::callout [type="tip"]`
    Callout {
        /// The `type` attribute.
        kind: CalloutKind,
        /// The `title` attribute.
        title: Option<String>,
        /// The blocks inside.
        children: Vec<Block>,
        /// Position of the whole block.
        span: Span,
    },
    /// `> quoted text`. Holds any blocks, and can nest.
    Quote {
        /// The blocks inside, with the `>` markers removed.
        children: Vec<Block>,
        /// Position of all the quote lines.
        span: Span,
    },
    /// `:::table`
    Table {
        /// One entry per column, from the optional `|:---:|` row.
        /// Missing in older JSON: it then defaults to an empty list.
        #[serde(default)]
        alignments: Vec<Alignment>,
        /// The first row. Headers allow formatting like body cells.
        headers: Vec<Vec<Inline>>,
        /// The other rows: row -> cell -> inlines.
        rows: Vec<Vec<Vec<Inline>>>,
        /// Position of the whole block.
        span: Span,
    },
    /// `:::columns`
    Columns {
        /// One `Vec<Block>` per column; the column count is `columns.len()`.
        columns: Vec<Vec<Block>>,
        /// Position of the whole block.
        span: Span,
    },
    /// A bullet or numbered list.
    List {
        /// `true` for `1.` items, `false` for `-` and `*` items.
        ordered: bool,
        /// Each item holds blocks: its text first, then any nested lists.
        items: Vec<Vec<Block>>,
        /// Position of the whole list.
        span: Span,
    },
}

/// How a table column is aligned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Alignment {
    /// No alignment was asked for (`---`).
    None,
    /// `:---`
    Left,
    /// `:---:`
    Center,
    /// `---:`
    Right,
}

/// The only callout styles allowed. Written in lowercase in JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CalloutKind {
    /// Neutral information (the default).
    Info,
    /// A helpful hint.
    Tip,
    /// Something to be careful about.
    Warning,
    /// Something that can cause harm.
    Danger,
}

/// Formatting inside a line of text.
///
/// `content` is required: serde cannot put a `type` tag directly inside
/// a bare string or array, so the payload gets its own field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Inline {
    /// Plain text.
    Text(String),
    /// `**bold**`
    Bold(Vec<Inline>),
    /// `*italic*`
    Italic(Vec<Inline>),
    /// `` `code` ``
    Code(String),
    /// `[label](url)`. The renderer must refuse unsafe URL schemes.
    Link {
        /// The clickable text.
        label: Vec<Inline>,
        /// The target, exactly as written.
        url: String,
    },
    /// `![alt](url)`. The renderer must refuse unsafe URL schemes.
    Image {
        /// The description for readers who cannot see the image (plain text).
        alt: String,
        /// The image address, exactly as written.
        url: String,
    },
}
