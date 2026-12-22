//! Release-readiness tests: packaging facts that are easy to break and only
//! hurt on release day (crates.io refuses a crate with missing metadata, or a
//! path dependency that has no version).

use std::fs;
use std::path::PathBuf;

/// The project root (the folder with the workspace `Cargo.toml`).
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(relative: &str) -> String {
    let path = root().join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// The `version` in the `[workspace.package]` section.
fn workspace_version() -> String {
    let manifest = read("Cargo.toml");
    let section = manifest
        .split("[workspace.package]")
        .nth(1)
        .expect("a [workspace.package] section");
    let line = section
        .lines()
        .find(|line| line.starts_with("version = "))
        .expect("a workspace version");
    line.trim_start_matches("version = ")
        .trim_matches('"')
        .to_string()
}

const PUBLISHED: [&str; 2] = ["docmark-core", "docmark-cli"];

#[test]
fn the_workspace_describes_where_the_project_lives() {
    let manifest = read("Cargo.toml");
    assert!(
        manifest.contains("repository = \"https://github.com/"),
        "repository"
    );
    assert!(manifest.contains("homepage = \""), "homepage");
    // crates.io allows at most 5 keywords of up to 20 characters.
    let line = manifest
        .lines()
        .find(|line| line.starts_with("keywords = "))
        .expect("workspace keywords");
    let keywords: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
    assert!(!keywords.is_empty() && keywords.len() <= 5, "{keywords:?}");
    assert!(keywords.iter().all(|k| k.len() <= 20), "{keywords:?}");
}

#[test]
fn published_crates_have_the_metadata_crates_io_requires() {
    let license = read("LICENSE");
    for name in PUBLISHED {
        let manifest = read(&format!("crates/{name}/Cargo.toml"));
        for needed in [
            "description = \"",
            "readme = \"README.md\"",
            "license.workspace = true",
            "repository.workspace = true",
            "keywords.workspace = true",
            "categories = [",
        ] {
            assert!(manifest.contains(needed), "{name}: missing `{needed}`");
        }
        let readme = read(&format!("crates/{name}/README.md"));
        assert!(readme.len() > 200, "{name}: README is too short");
        // The license text must travel with each crate, and match the original.
        assert_eq!(
            read(&format!("crates/{name}/LICENSE")),
            license,
            "{name}: LICENSE differs"
        );
    }
}

#[test]
fn the_cli_depends_on_the_core_with_the_workspace_version() {
    let manifest = read("crates/docmark-cli/Cargo.toml");
    let line = manifest
        .lines()
        .find(|line| line.starts_with("docmark-core = "))
        .expect("the CLI depends on the core");
    assert!(line.contains("path = \"../docmark-core\""), "{line}");
    let wanted = format!("version = \"{}\"", workspace_version());
    assert!(
        line.contains(&wanted),
        "the dependency must say `{wanted}`, or `cargo publish` fails: {line}"
    );
}

#[test]
fn the_test_crate_is_never_published() {
    assert!(read("tests/Cargo.toml").contains("publish = false"));
}
