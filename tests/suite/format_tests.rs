use docmark_core::{check, format_docmark};

#[test]
fn formats_whitespace_headings_and_meta_idempotently() {
    let input = "\u{feff}@meta{\r\ntitle: \"Hi\"   \r\n}\r\n\r\n\r\n#   Hello   \r\n\r\n\r\nBody   \r\n\r\n:::code [lang=\"text\"]\r\nkeep   trailing  \r\n:::\r\n";
    let once = format_docmark(input);
    let twice = format_docmark(&once);
    assert_eq!(once, twice);

    let expected = "@meta {\n  title: \"Hi\"\n}\n\n# Hello\n\nBody\n\n:::code [lang=\"text\"]\nkeep   trailing  \n:::\n";
    assert_eq!(once, expected);

    let (_doc, problems) = check(&once);
    assert!(problems.is_empty(), "unexpected diagnostics: {problems:?}");
}
