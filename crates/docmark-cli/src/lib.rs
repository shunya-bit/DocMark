//! The `docmark` command-line interface, written as a library so that tests
//! can run commands in-process and capture their output.
//!
//! Exit codes: 0 = success, 1 = problems found in the documents,
//! 2 = usage mistake or a file that could not be read.

mod commands;

use std::io::{self, Read, Write};

/// Exit code: everything is fine.
pub const EXIT_OK: u8 = 0;
/// Exit code: the documents have problems.
pub const EXIT_PROBLEMS: u8 = 1;
/// Exit code: wrong command line, or unreadable input.
pub const EXIT_FAILURE: u8 = 2;

/// Text shown by `docmark help`.
pub const USAGE: &str = "\
docmark: check, render and inspect DocMark (.dmk) files

USAGE:
    docmark <command> [options]

COMMANDS:
    check <path>...      Find problems in files or folders (use - for standard input)
    html <file>          Render a file as HTML
    ast <file>           Print the document tree as JSON
    explain [CODE]       Explain an error code, e.g. `docmark explain DM010`
    help                 Show this message

OPTIONS:
    check:  --deny-warnings        Exit with 1 when there are warnings too
    html:   -o, --output <file>    Write to a file instead of standard output
            --fragment             Only the body content, not a full page
    ast:    --compact              Print the JSON on one line
    -h, --help                     Show this message
    -V, --version                  Show the version

Folders are searched for .dmk files (hidden folders, `target` and
`node_modules` are skipped). Use `-` as the file name to read standard input.

EXIT CODES:
    0  success
    1  problems were found in the documents (errors; warnings with --deny-warnings)
    2  wrong command line, or a file or folder could not be read
";

/// Why a command stopped early.
#[derive(Debug)]
pub(crate) enum CliError {
    /// The command line is wrong. Shown with a hint, exit code 2.
    Usage(String),
    /// Something else went wrong, such as a missing file. Exit code 2.
    Failure(String),
    /// Writing the output failed.
    Io(io::Error),
    /// `--help` was given for a command.
    Help,
}

impl From<io::Error> for CliError {
    fn from(error: io::Error) -> Self {
        CliError::Io(error)
    }
}

/// Run the program. `args` excludes the program name. Returns the exit code.
pub fn run(args: &[String], stdin: &mut dyn Read, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let Some((command, rest)) = args.split_first() else {
        let _ = write!(err, "{USAGE}");
        return EXIT_FAILURE;
    };

    let result = match command.as_str() {
        "check" => commands::check(rest, stdin, out, err),
        "html" => commands::html(rest, stdin, out, err),
        "ast" => commands::ast(rest, stdin, out, err),
        "explain" => commands::explain(rest, out),
        "help" | "-h" | "--help" => Err(CliError::Help),
        "-V" | "--version" | "version" => writeln!(out, "docmark {}", env!("CARGO_PKG_VERSION"))
            .map(|()| EXIT_OK)
            .map_err(CliError::Io),
        other => Err(CliError::Usage(format!("unknown command `{other}`"))),
    };

    match result {
        Ok(code) => code,
        Err(CliError::Help) => {
            let _ = write!(out, "{USAGE}");
            EXIT_OK
        }
        Err(CliError::Usage(message)) => {
            let _ = writeln!(
                err,
                "error: {}\n\nRun `docmark help` for usage.",
                commands::sanitize_terminal(&message)
            );
            EXIT_FAILURE
        }
        Err(CliError::Failure(message)) => {
            let _ = writeln!(err, "error: {}", commands::sanitize_terminal(&message));
            EXIT_FAILURE
        }
        // The reader closed the pipe (`| head`): stop quietly.
        Err(CliError::Io(error)) if error.kind() == io::ErrorKind::BrokenPipe => EXIT_OK,
        Err(CliError::Io(error)) => {
            let _ = writeln!(err, "error: cannot write output: {error}");
            EXIT_FAILURE
        }
    }
}
