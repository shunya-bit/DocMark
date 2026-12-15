//! Position tests: spans and line/column lookup.

use docmark_core::{LineCol, LineIndex, Span};

#[test]
fn merge_covers_both_spans_in_any_order() {
    let (a, b) = (Span::new(2, 4), Span::new(8, 9));
    assert_eq!(a.merge(b), Span::new(2, 9));
    assert_eq!(b.merge(a), Span::new(2, 9));
}

#[test]
fn positions_count_characters_not_bytes() {
    let index = LineIndex::new("ab\né x\n");
    assert_eq!(index.line_col(0), LineCol { line: 1, column: 1 });
    // 'é' is two bytes, so byte 5 is still only the second character.
    assert_eq!(index.line_col(5), LineCol { line: 2, column: 2 });
    // Inside 'é' and past the end must not panic.
    assert_eq!(index.line_col(4), LineCol { line: 2, column: 1 });
    assert_eq!(index.line_col(999), LineCol { line: 3, column: 1 });
}

#[test]
fn empty_file_is_line_one() {
    assert_eq!(
        LineIndex::new("").line_col(0),
        LineCol { line: 1, column: 1 }
    );
}
