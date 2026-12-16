//! Fixture tests: real `.dm` files checked as a whole.
//!
//! * `tests/valid/*.dm` must produce no problems at all.
//! * `tests/invalid/DMxxx_name.dm` must report the code in its file name.
//!   To cover a new mistake, add a file here; no Rust code is needed.

use docmark_core::check;
use std::fs;
use std::path::PathBuf;

/// Every `.dm` file in a folder next to this crate, as (name, text).
fn fixtures(folder: &str) -> Vec<(String, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(folder);
    let mut files: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()))
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "dm"))
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let text = fs::read_to_string(entry.path()).expect("readable file");
            (name, text)
        })
        .collect();
    files.sort();
    files
}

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
    assert!(files.len() >= 9, "expected at least 9 fixtures");
    for (name, text) in files {
        let expected = &name[..5];
        let (_, problems) = check(&text);
        let found: Vec<String> = problems.iter().map(|d| format!("{:?}", d.code)).collect();
        assert!(found.iter().any(|c| c == expected), "{name}: got {found:?}");
    }
}
