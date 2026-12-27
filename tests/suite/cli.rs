//! Command-line tests. Most run the CLI in-process (fast, output captured);
//! a few start the real `docmark` program to check exit codes end to end.

use docmark_cli::{EXIT_FAILURE, EXIT_OK, EXIT_PROBLEMS};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Run a command in-process. Returns (exit code, stdout, stderr).
fn run(args: &[&str], stdin: &[u8]) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let (mut input, mut out, mut err) = (stdin, Vec::new(), Vec::new());
    let code = docmark_cli::run(&args, &mut input, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).expect("stdout is text"),
        String::from_utf8(err).expect("stderr is text"),
    )
}

/// A scratch folder that is deleted when it goes out of scope.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("docmark-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        TempDir(dir)
    }

    /// Write a file below this folder. `relative` always uses `/`.
    fn write(&self, relative: &str, text: &str) -> String {
        // Join one part at a time, so Windows gets `\` all the way through,
        // exactly as the program prints the path.
        let path = relative
            .split('/')
            .fold(self.0.clone(), |path, part| path.join(part));
        fs::create_dir_all(path.parent().expect("has parent")).expect("create folders");
        fs::write(&path, text).expect("write file");
        path.to_string_lossy().into_owned()
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const UNCLOSED: &[u8] = b":::code\nx\n";
const WARNING_ONLY: &[u8] = b"[a](javascript:x)\n";

// ---------------------------------------------------------------------
// General
// ---------------------------------------------------------------------

#[test]
fn version_and_help() {
    let (code, out, _) = run(&["--version"], b"");
    assert_eq!(code, EXIT_OK);
    assert!(out.starts_with("docmark "), "{out}");

    for flag in ["help", "--help", "-h"] {
        let (code, out, _) = run(&[flag], b"");
        assert_eq!(code, EXIT_OK);
        assert!(out.contains("COMMANDS:") && out.contains("EXIT CODES:"));
    }
    // Help for a single command works too.
    assert_eq!(run(&["html", "--help"], b"").0, EXIT_OK);
}

#[test]
fn wrong_command_lines_exit_with_2_and_a_hint() {
    for args in [
        &[][..],
        &["frobnicate"],
        &["check"],
        &["check", "--nope", "-"],
        &["html"],
        &["html", "-", "-"],
        &["html", "-o"],
        &["ast", "--fragment", "-"],
        &["explain", "DM010", "DM011"],
        &["check", "-", "-"], // standard input can only be read once
    ] {
        let (code, out, err) = run(args, b"");
        assert_eq!(code, EXIT_FAILURE, "{args:?}");
        assert!(out.is_empty(), "{args:?}: stdout should be empty");
        assert!(err.contains("docmark"), "{args:?}: {err}");
    }
}

#[test]
fn input_that_cannot_be_used_exits_with_2() {
    let (code, _, err) = run(&["check", "-"], &[0xff, 0xfe, b'x']);
    assert_eq!(code, EXIT_FAILURE);
    assert!(err.contains("not valid UTF-8"), "{err}");

    let (code, _, err) = run(&["check", "no/such/file.dmk"], b"");
    assert_eq!(code, EXIT_FAILURE);
    assert!(err.contains("no/such/file.dmk"), "{err}");
}

// ---------------------------------------------------------------------
// check
// ---------------------------------------------------------------------

#[test]
fn check_clean_input() {
    let (code, out, _) = run(&["check", "-"], b"# Hello\n");
    assert_eq!(code, EXIT_OK);
    assert_eq!(out, "checked 1 file(s): 0 error(s), 0 warning(s)\n");
}

#[test]
fn check_reports_errors_with_position() {
    let (code, out, _) = run(&["check", "-"], UNCLOSED);
    assert_eq!(code, EXIT_PROBLEMS);
    assert!(
        out.contains("<stdin>:1:1: error[DM010]: Unclosed block"),
        "{out}"
    );
    assert!(out.ends_with("checked 1 file(s): 1 error(s), 0 warning(s)\n"));
}

#[test]
fn warnings_fail_only_with_deny_warnings() {
    let (code, out, _) = run(&["check", "-"], WARNING_ONLY);
    assert_eq!(code, EXIT_OK);
    assert!(out.contains("warning[DM040]"), "{out}");
    assert_eq!(
        run(&["check", "--deny-warnings", "-"], WARNING_ONLY).0,
        EXIT_PROBLEMS
    );
}

#[test]
fn check_walks_folders_and_skips_hidden_ones() {
    let dir = TempDir::new("walk");
    dir.write("good.dmk", "# Fine\n");
    let bad = dir.write("sub/deeper/bad.dmk", ":::code\nx\n");
    dir.write("notes.txt", ":::code\n"); // not a .dmk file
    dir.write(".hidden/skipped.dmk", ":::code\n"); // hidden folder
    dir.write("target/skipped.dmk", ":::code\n"); // build folder

    let (code, out, _) = run(&["check", dir.path().to_str().expect("utf-8 path")], b"");
    assert_eq!(code, EXIT_PROBLEMS);
    assert!(out.contains("checked 2 file(s): 1 error(s)"), "{out}");
    assert!(out.contains(&format!("{bad}:1:1: error[DM010]")), "{out}");

    // The .dmk extension may be written in capitals.
    dir.write("SHOUT.DMK", ":::code\nx\n");
    let (_, out, _) = run(&["check", dir.path().to_str().expect("utf-8 path")], b"");
    assert!(out.contains("checked 3 file(s): 2 error(s)"), "{out}");

    // An empty folder is a mistake worth telling about.
    let empty = TempDir::new("empty");
    let (code, _, err) = run(&["check", empty.path().to_str().expect("utf-8 path")], b"");
    assert_eq!(code, EXIT_FAILURE);
    assert!(err.contains("no .dmk files found"), "{err}");
}

// ---------------------------------------------------------------------
// html
// ---------------------------------------------------------------------

#[test]
fn html_renders_a_page_or_a_fragment() {
    let (code, out, err) = run(&["html", "-"], b"# Hi\n");
    assert_eq!(code, EXIT_OK);
    assert!(out.starts_with("<!DOCTYPE html>"), "{out}");
    assert!(err.is_empty());

    let (_, out, _) = run(&["html", "--fragment", "-"], b"# Hi\n");
    assert_eq!(out, "<h1>Hi</h1>\n");
}

#[test]
fn html_writes_to_a_file_with_output() {
    let dir = TempDir::new("html-out");
    let target = dir.path().join("page.html");
    let target = target.to_str().expect("utf-8 path");
    let (code, out, _) = run(&["html", "-o", target, "--fragment", "-"], b"# Hi\n");
    assert_eq!(code, EXIT_OK);
    assert!(out.is_empty(), "nothing goes to stdout");
    assert_eq!(
        fs::read_to_string(target).expect("file written"),
        "<h1>Hi</h1>\n"
    );
}

#[test]
fn html_keeps_problems_out_of_the_html_but_still_fails() {
    let (code, out, err) = run(&["html", "--fragment", "-"], b"# A {#x}\n# B {#x}\n");
    assert_eq!(code, EXIT_PROBLEMS);
    assert!(
        out.starts_with("<h1 id=\"x\">A</h1>"),
        "document is still produced: {out}"
    );
    assert!(!out.contains("DM020"));
    assert!(err.contains("<stdin>:2:1: error[DM020]"), "{err}");
}

// ---------------------------------------------------------------------
// ast
// ---------------------------------------------------------------------

#[test]
fn ast_prints_json() {
    let (code, out, _) = run(&["ast", "--compact", "-"], b"# Hi\n");
    assert_eq!(code, EXIT_OK);
    assert_eq!(out.lines().count(), 1, "compact output is one line");
    let json: serde_json::Value = serde_json::from_str(&out).expect("valid JSON");
    assert_eq!(json["blocks"][0]["type"], "heading");
    assert_eq!(json["blocks"][0]["inlines"][0]["text"], "Hi");

    let (_, pretty, _) = run(&["ast", "-"], b"# Hi\n");
    assert!(pretty.lines().count() > 5, "pretty output has many lines");
    let again: serde_json::Value = serde_json::from_str(&pretty).expect("valid JSON");
    assert_eq!(again, json, "same data either way");

    let json: serde_json::Value = serde_json::from_str(&out).expect("valid JSON");
    assert_eq!(json["version"], 1);
    assert_eq!(json["blocks"][0]["type"], "heading");
}

// ---------------------------------------------------------------------
// explain
// ---------------------------------------------------------------------

#[test]
fn explain_shows_one_code_or_lists_all() {
    let (code, out, _) = run(&["explain", "dm010"], b"");
    assert_eq!(code, EXIT_OK);
    assert!(out.starts_with("DM010: Unclosed block\n\n"), "{out}");
    assert!(out.contains("Fix:"));

    let (code, out, _) = run(&["explain"], b"");
    assert_eq!(code, EXIT_OK);
    assert!(out.contains("DM001") && out.contains("DM040"));

    let (code, _, err) = run(&["explain", "DM999"], b"");
    assert_eq!(code, EXIT_FAILURE);
    assert!(err.contains("unknown error code"), "{err}");
}

// ---------------------------------------------------------------------
// The real program
// ---------------------------------------------------------------------

/// Start the real `docmark` program through cargo.
fn program(args: &[&str], stdin: &[u8]) -> std::process::Output {
    let mut child = Command::new(env!("CARGO"))
        .args(["run", "--quiet", "-p", "docmark-cli", "--"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("could not start cargo");
    // Ignore a write error: the program may exit before reading everything.
    let _ = child.stdin.take().expect("stdin is piped").write_all(stdin);
    child.wait_with_output().expect("program finished")
}

#[test]
fn real_program_prints_version_and_sets_exit_codes() {
    let out = program(&["--version"], b"");
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("docmark "));

    assert_eq!(program(&["check", "-"], b"# fine\n").status.code(), Some(0));
    assert_eq!(program(&["check", "-"], UNCLOSED).status.code(), Some(1));
    assert_eq!(program(&["nonsense"], b"").status.code(), Some(2));
}

// ---------------------------------------------------------------------
// Unreadable folders and files (needs Unix permissions)
// ---------------------------------------------------------------------

#[cfg(unix)]
#[test]
fn unreadable_entries_are_reported_and_fail_the_check() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new("unreadable");
    dir.write("good.dmk", "# Fine\n");
    let secret_file = dir.write("secret.dmk", "# Hidden\n");
    dir.write("locked/inside.dmk", "# Inside\n");
    let locked_dir = dir.path().join("locked");
    let set_mode = |path: &str, mode: u32| {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("set permissions");
    };
    set_mode(&secret_file, 0o000);
    set_mode(locked_dir.to_str().expect("utf-8 path"), 0o000);

    // Running as root ignores permissions; then there is nothing to test.
    let enforced = fs::read_dir(&locked_dir).is_err() && fs::read(&secret_file).is_err();
    let result = run(&["check", dir.path().to_str().expect("utf-8 path")], b"");

    // Restore access first, so the folder can be cleaned up even if we fail.
    set_mode(&secret_file, 0o644);
    set_mode(locked_dir.to_str().expect("utf-8 path"), 0o755);
    if !enforced {
        return;
    }

    let (code, out, err) = result;
    assert_eq!(code, EXIT_FAILURE, "an incomplete check must not pass");
    assert!(err.contains("cannot read folder"), "{err}");
    assert!(err.contains("secret.dmk"), "{err}");
    // The readable file was still checked.
    assert!(out.contains("checked 2 file(s)"), "{out}");
}

#[cfg(unix)]
#[test]
fn a_folder_with_only_unreadable_entries_gives_one_clear_message() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new("only-unreadable");
    dir.write("locked/inside.dmk", "# Inside\n");
    let locked = dir.path().join("locked");
    let locked_name = locked.to_str().expect("utf-8 path").to_string();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).expect("set permissions");

    // Running as root ignores permissions; then there is nothing to test.
    let enforced = fs::read_dir(&locked).is_err();
    let result = run(&["check", dir.path().to_str().expect("utf-8 path")], b"");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).expect("restore permissions");
    if !enforced {
        return;
    }

    let (code, out, err) = result;
    assert_eq!(code, EXIT_FAILURE);
    assert!(err.contains("cannot read folder"), "{err}");
    assert!(err.contains(&locked_name), "{err}");
    // The folder problem is the whole story: no second, misleading message.
    assert!(!err.contains("no .dmk files found"), "{err}");
    assert!(out.is_empty(), "{out}");
}

// ---------------------------------------------------------------------
// Markdown-habit warnings
// ---------------------------------------------------------------------

#[test]
fn markdown_habits_warn_but_do_not_fail_unless_asked() {
    let markdown = b"This is _important_.\n";
    let (code, out, _) = run(&["check", "-"], markdown);
    assert_eq!(code, EXIT_OK, "a warning alone does not fail the check");
    assert!(out.contains("<stdin>:1:9: warning[DM060]"), "{out}");
    assert!(out.contains("1 warning"), "{out}");
    assert_eq!(
        run(&["check", "--deny-warnings", "-"], markdown).0,
        EXIT_PROBLEMS
    );

    // `docmark html` shows the same warning on the error stream.
    let (code, out, err) = run(&["html", "--fragment", "-"], markdown);
    assert_eq!(code, EXIT_OK);
    assert_eq!(
        out, "<p>This is _important_.</p>\n",
        "the output is unchanged"
    );
    assert!(err.contains("warning[DM060]"), "{err}");
}

#[test]
fn explain_dm060_lists_the_habits() {
    let (code, out, _) = run(&["explain", "DM060"], b"");
    assert_eq!(code, EXIT_OK);
    for word in ["code fence", "table", "front matter", "emphasis", "Fix:"] {
        assert!(out.contains(word), "{word}: {out}");
    }
}
