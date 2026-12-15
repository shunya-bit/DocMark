//! Error and warning message tests.

use docmark_core::{Code, Diagnostic, LineIndex, Severity, Span};

#[test]
fn errors_render_with_position() {
    let index = LineIndex::new("ok\n:::code\n");
    let diag = Diagnostic::error(Code::DM010, "Unclosed block", Span::new(3, 10));
    assert_eq!(diag.render(&index), "2:1: error[DM010]: Unclosed block");
}

#[test]
fn warnings_are_marked_as_warnings() {
    let diag = Diagnostic::warning(Code::DM020, "Duplicate id", Span::new(0, 1));
    assert_eq!(diag.severity, Severity::Warning);
    assert_eq!(
        diag.render(&LineIndex::new("x")),
        "1:1: warning[DM020]: Duplicate id"
    );
}
