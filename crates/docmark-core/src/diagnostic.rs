//! Structured errors and warnings. The parser collects these and keeps
//! going, so one mistake does not hide the rest.

use crate::span::{LineIndex, Span};
use serde::{Deserialize, Serialize};

/// Errors make `check` fail; warnings are only reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

/// Stable error codes. Keep `spec/errors.md` in step with this list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Code {
    /// `@meta` is not the first non-blank construct.
    DM001,
    /// Unknown block type after `:::`.
    DM002,
    /// Badly written block attributes.
    DM003,
    /// Badly written line inside `@meta`.
    DM004,
    /// A `:::` block was never closed.
    DM010,
    /// A closing fence with no matching opener.
    DM011,
    /// Blocks or lists are nested too deeply.
    DM012,
    /// Two headings share one `{#id}`.
    DM020,
    /// A table row has the wrong number of cells.
    DM030,
    /// Missing or unknown callout type.
    DM031,
    /// A link uses a URL scheme that is never rendered (warning).
    DM040,
}

/// One problem found in a file: what, how serious, and where.
impl Code {
    /// Every code, in order. A test keeps this in step with `spec/errors.md`.
    pub const ALL: [Code; 11] = [
        Code::DM001,
        Code::DM002,
        Code::DM003,
        Code::DM004,
        Code::DM010,
        Code::DM011,
        Code::DM012,
        Code::DM020,
        Code::DM030,
        Code::DM031,
        Code::DM040,
    ];

    /// Look a code up by name, ignoring case: `"dm010"` finds `DM010`.
    pub fn from_name(name: &str) -> Option<Code> {
        Code::ALL
            .into_iter()
            .find(|code| code.to_string().eq_ignore_ascii_case(name.trim()))
    }

    /// One-line summary.
    pub fn title(self) -> &'static str {
        match self {
            Code::DM001 => "@meta is not the first thing in the file",
            Code::DM002 => "Unknown block type",
            Code::DM003 => "Badly written block attributes",
            Code::DM004 => "Badly written line inside @meta",
            Code::DM010 => "Unclosed block",
            Code::DM011 => "Closing fence with no matching opener",
            Code::DM012 => "Blocks or lists are nested too deeply",
            Code::DM020 => "Duplicate heading id",
            Code::DM030 => "Table row has the wrong shape",
            Code::DM031 => "Missing or unknown callout type",
            Code::DM040 => "Link uses a blocked URL scheme (warning)",
        }
    }

    /// A short explanation with the usual fix, shown by `docmark explain`.
    pub fn explanation(self) -> &'static str {
        match self {
            Code::DM001 => {
                r#"The @meta header must come before any other content. Blank lines before it are fine.
DocMark still reads the header, but it reports this so the file stays predictable.
Fix: move the whole @meta { ... } block to the top of the file."#
            }
            Code::DM002 => {
                r#"A line starting with ::: names a block type DocMark does not know.
The types are code, math, callout, table and columns, all in lowercase.
The content inside is kept and treated as ordinary text.
Fix: correct the spelling. The message suggests a close match when there is one."#
            }
            Code::DM003 => {
                r#"Attributes go in square brackets after the block type, as key="value" pairs
separated by spaces, for example:  :::callout [type="tip" title="Note"]
Values must be in double quotes (use \" for a quote inside). Unknown keys,
repeated keys and a missing space between pairs are also reported.
Fix: write each attribute as key="value" and separate them with spaces."#
            }
            Code::DM004 => {
                r#"Every line inside @meta { ... } must look like  key: value  where the value is a
"quoted string", a number, true, false, or a list such as ["a", "b"].
Keys may not repeat, and numbers must be finite.
Fix: correct or remove the line the message points at."#
            }
            Code::DM010 => {
                r#"A ::: block was opened but never closed. The closing line needs the same number
of colons as the opening line. The error points at the line where the block
began. The same code is used when @meta is missing its closing }.
Fix: add the missing closing line."#
            }
            Code::DM011 => {
                r#"A line made only of colons (such as :::) was found, but no block is open.
Fix: delete the line, or add the opening line of the block it should close."#
            }
            Code::DM012 => {
                r#"Blocks or lists are nested more than 32 levels deep. Deeper content is not
nested any further.
Fix: flatten the structure."#
            }
            Code::DM020 => {
                r#"Two headings use the same {#id}. Ids must be unique, so a link such as
[see](#intro) always reaches one place.
Fix: rename one of the ids."#
            }
            Code::DM030 => {
                r#"Table rows must start and end with | and have as many cells as the header row.
Use \| for a literal pipe character.
Fix: add or remove cells, or add the missing | at the end of the row."#
            }
            Code::DM031 => {
                r#"A callout needs a type: info, tip, warning or danger, for example
:::callout [type="tip"]. Without a valid type it is shown as info.
Fix: add or correct the type attribute."#
            }
            Code::DM040 => {
                r#"A link target uses a scheme DocMark never turns into a link, such as javascript:
or data:. Only http, https, mailto and links without a scheme (#id, /path,
page.html) are allowed. The label is shown as plain text instead.
Fix: use an allowed URL."#
            }
        }
    }
}

impl std::fmt::Display for Code {
    /// Prints the code as written in `spec/errors.md`, such as `DM010`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self, f)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: Code,
    pub severity: Severity,
    pub message: String,
    pub span: Span,
}

impl Diagnostic {
    /// Create an error. `impl Into<String>` accepts both `&str` and `String`.
    pub fn error(code: Code, message: impl Into<String>, span: Span) -> Self {
        Self {
            code,
            severity: Severity::Error,
            message: message.into(),
            span,
        }
    }

    /// Same as `error`, but with warning severity.
    pub fn warning(code: Code, message: impl Into<String>, span: Span) -> Self {
        Self {
            severity: Severity::Warning,
            ..Self::error(code, message, span)
        }
    }

    /// Format as `line:column: error[DM010]: message`.
    pub fn render(&self, index: &LineIndex<'_>) -> String {
        let pos = index.line_col(self.span.start);
        let level = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        format!(
            "{}:{}: {}[{}]: {}",
            pos.line, pos.column, level, self.code, self.message
        )
    }
}
