//! The syntax tree. Every output (HTML, JSON, ...) reads these types.
//!
//! In JSON, enums carry a `"type"` field (`"heading"`, `"bold"`, ...) and
//! every block has a byte-offset `"span"`.

use crate::span::Span;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Current AST JSON schema version.
///
/// Older JSON documents that omit the `version` field are interpreted as
/// schema version `1`.
pub const SCHEMA_VERSION: u32 = 1;

fn default_schema_version() -> u32 {
    SCHEMA_VERSION
}

/// Root of the tree: one `.dmk` file becomes one `Document`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Document {
    /// Schema version of the AST JSON layout. Missing in older JSON defaults to `1`.
    #[serde(default = "default_schema_version")]
    pub version: u32,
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
        /// The items, in order.
        items: Vec<ListItem>,
        /// Position of the whole list.
        span: Span,
    },
    /// `---` or `***` on a line of its own: a thematic break.
    Rule {
        /// Position of the line.
        span: Span,
    },
}

/// One item of a list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListItem {
    /// For task items: `Some(false)` for `- [ ]`, `Some(true)` for `- [x]`.
    /// `None` for ordinary items.
    #[serde(default)]
    pub checked: Option<bool>,
    /// The item's blocks: its text first, then any nested lists.
    pub children: Vec<Block>,
    /// Position of the item, including its continuation lines and nested lists.
    pub span: Span,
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

/// Formatting inside a line of text. Every node knows exactly where it
/// sits in the source, so a warning can point at one link instead of a
/// whole paragraph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Inline {
    /// Plain text.
    Text {
        /// The text, after escapes such as `\*` are resolved.
        text: String,
        /// The source bytes it came from.
        span: Span,
    },
    /// `**bold**`
    Bold {
        /// The formatted content.
        children: Vec<Inline>,
        /// From the opening `**` to the closing `**`.
        span: Span,
    },
    /// `*italic*`
    Italic {
        /// The formatted content.
        children: Vec<Inline>,
        /// From the opening `*` to the closing `*`.
        span: Span,
    },
    /// `~~strikethrough~~`
    Strike {
        /// The formatted content.
        children: Vec<Inline>,
        /// From the opening `~~` to the closing `~~`.
        span: Span,
    },
    /// `` `code` ``
    Code {
        /// The code, without the backticks.
        text: String,
        /// Including the backticks.
        span: Span,
    },
    /// `[label](url)`. The renderer must refuse unsafe URL schemes.
    Link {
        /// The clickable text.
        label: Vec<Inline>,
        /// The target, exactly as written.
        url: String,
        /// From `[` to `)`.
        span: Span,
    },
    /// `![alt](url)`. The renderer must refuse unsafe URL schemes.
    Image {
        /// The description for readers who cannot see the image (plain text).
        alt: String,
        /// The image address, exactly as written.
        url: String,
        /// From `![` to `)`.
        span: Span,
    },
}

impl Inline {
    /// Where this node sits in the source.
    pub fn span(&self) -> Span {
        match self {
            Inline::Text { span, .. }
            | Inline::Bold { span, .. }
            | Inline::Italic { span, .. }
            | Inline::Strike { span, .. }
            | Inline::Code { span, .. }
            | Inline::Link { span, .. }
            | Inline::Image { span, .. } => *span,
        }
    }
}
