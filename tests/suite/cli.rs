//! Smoke test: the `docmark` program builds, runs and prints its version.

use std::process::Command;

#[test]
fn prints_version() {
    // `CARGO` is the path of the cargo that is running this test.
    let out = Command::new(env!("CARGO"))
        .args(["run", "--quiet", "-p", "docmark-cli"])
        .output()
        .expect("could not start cargo");
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.starts_with("docmark "), "got: {stdout}");
}
