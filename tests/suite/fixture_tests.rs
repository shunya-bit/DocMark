//! Fixture tests: real `.dmk` files checked as a whole.
//!
//! * `tests/valid/*.dmk` must produce no problems at all.
//! * `tests/invalid/DMxxx_name.dmk` must report the code in its file name.
//!   To cover a new mistake, add a file here; no Rust code is needed.

use docmark_core::check;
use docmark_tests::fixtures;

#[test]
fn valid_files_have_no_problems() {
    let files = fixtures("valid");
    assert!(!files.is_empty(), "no valid fixtures found");
    for (name, text) in files {
        let (_, problems) = check(&text);
        assert!(problems.is_empty(), "{name}: {problems:?}");
    }
}

#[test]
fn invalid_files_report_the_code_in_their_name() {
    let files = fixtures("invalid");
    // Guards against the test passing because the folder is empty.
    assert!(files.len() >= 14, "expected at least 14 fixtures");
    for (name, text) in files {
        let expected = &name[..5];
        let (_, problems) = check(&text);
        let found: Vec<String> = problems.iter().map(|d| d.code.to_string()).collect();
        assert!(found.iter().any(|c| c == expected), "{name}: got {found:?}");
    }
}
