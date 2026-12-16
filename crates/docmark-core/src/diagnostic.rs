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
