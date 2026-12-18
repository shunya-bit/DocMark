//! The commands: `check`, `html`, `ast` and `explain`.

use crate::{CliError, EXIT_OK, EXIT_PROBLEMS};
use docmark_core::{check as check_source, render_html_with, Code, Diagnostic, HtmlOptions};
use docmark_core::{LineIndex, Severity};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------
// Command-line parsing (hand-written: no dependencies needed)
// ---------------------------------------------------------------------

/// What the user typed after the command name.
struct Args {
    /// Files and folders (`-` means standard input).
    paths: Vec<String>,
    /// Flags such as `--fragment`.
    flags: Vec<String>,
    /// The value of `-o` / `--output`.
    output: Option<String>,
}

impl Args {
    fn has(&self, flag: &str) -> bool {
        self.flags.iter().any(|f| f == flag)
    }
}

/// Split `args` into paths, flags and `--output`. Only `flags` are accepted
/// as options; anything else starting with `-` is a usage error.
fn parse_args(args: &[String], flags: &[&str], takes_output: bool) -> Result<Args, CliError> {
    let mut parsed = Args {
        paths: Vec::new(),
        flags: Vec::new(),
        output: None,
    };
    let mut iter = args.iter();
    let mut only_paths = false; // after `--`, everything is a path
    while let Some(arg) = iter.next() {
        if only_paths || arg == "-" || !arg.starts_with('-') {
            parsed.paths.push(arg.clone());
            continue;
        }
        match arg.as_str() {
            "--" => only_paths = true,
            "-h" | "--help" => return Err(CliError::Help),
            "-o" | "--output" if takes_output => {
                let value = iter
                    .next()
                    .ok_or_else(|| CliError::Usage(format!("`{arg}` needs a file name")))?;
                parsed.output = Some(value.clone());
            }
            flag if flags.contains(&flag) => parsed.flags.push(flag.to_string()),
            other => return Err(CliError::Usage(format!("unknown option `{other}`"))),
        }
    }
    Ok(parsed)
}

/// The one file a command works on.
fn single_path<'a>(args: &'a Args, command: &str) -> Result<&'a str, CliError> {
    match args.paths.as_slice() {
        [path] => Ok(path),
        _ => Err(CliError::Usage(format!(
            "`{command}` needs exactly one file (or - for standard input)"
        ))),
    }
}

// ---------------------------------------------------------------------
// Reading input and reporting problems
// ---------------------------------------------------------------------

/// How a path is shown in messages.
fn display(path: &str) -> &str {
    if path == "-" {
        "<stdin>"
    } else {
        path
    }
}

/// Read a whole file (or standard input) as UTF-8 text.
fn read_source(path: &str, stdin: &mut dyn Read) -> Result<String, CliError> {
    let bytes = if path == "-" {
        let mut bytes = Vec::new();
        stdin
            .read_to_end(&mut bytes)
            .map_err(|e| CliError::Failure(format!("cannot read standard input: {e}")))?;
        bytes
    } else {
        fs::read(path).map_err(|e| CliError::Failure(format!("cannot read {path}: {e}")))?
    };
    // The core refuses sources over 4 GiB, so stop here with a clear message.
    if u32::try_from(bytes.len()).is_err() {
        return Err(CliError::Failure(format!(
            "{}: file is larger than 4 GiB",
            display(path)
        )));
    }
    String::from_utf8(bytes)
        .map_err(|_| CliError::Failure(format!("{}: not valid UTF-8 text", display(path))))
}

/// Print one line per problem: `file:line:column: error[DM010]: message`.
/// Returns how many errors and warnings there were.
fn report(
    out: &mut dyn Write,
    name: &str,
    source: &str,
    problems: &[Diagnostic],
) -> io::Result<(usize, usize)> {
    let index = LineIndex::new(source);
    let (mut errors, mut warnings) = (0, 0);
    for problem in problems {
        writeln!(out, "{name}:{}", problem.render(&index))?;
        match problem.severity {
            Severity::Error => errors += 1,
            Severity::Warning => warnings += 1,
        }
    }
    Ok((errors, warnings))
}

/// Expand files and folders into a list of files, folders in sorted order.
fn collect_files(paths: &[String]) -> Result<Vec<String>, CliError> {
    let mut files = Vec::new();
    for path in paths {
        if path == "-" {
            files.push(path.clone());
            continue;
        }
        let meta = fs::metadata(path).map_err(|e| CliError::Failure(format!("{path}: {e}")))?;
        if meta.is_dir() {
            walk(Path::new(path), &mut files)?;
        } else {
            // A file named on purpose is checked whatever its extension.
            files.push(path.clone());
        }
    }
    Ok(files)
}

/// Add every `.dm` file below `dir`. Symbolic links are not followed, so
/// a link loop cannot cause endless searching.
fn walk(dir: &Path, files: &mut Vec<String>) -> Result<(), CliError> {
    let read = |e: io::Error| CliError::Failure(format!("{}: {e}", dir.display()));
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(read)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        let name = name.unwrap_or_default();
        let kind = fs::symlink_metadata(&path).map(|m| m.file_type());
        let Ok(kind) = kind else { continue };
        if kind.is_dir() {
            if !name.starts_with('.') && name != "target" && name != "node_modules" {
                walk(&path, files)?;
            }
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("dm"))
        {
            files.push(path.to_string_lossy().into_owned());
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------
// The commands
// ---------------------------------------------------------------------

/// `docmark check <path>...`
pub fn check(args: &[String], stdin: &mut dyn Read, out: &mut dyn Write) -> Result<u8, CliError> {
    let args = parse_args(args, &["--deny-warnings"], false)?;
    if args.paths.is_empty() {
        return Err(CliError::Usage(
            "`check` needs at least one file or folder (or - for standard input)".into(),
        ));
    }
    // Standard input can only be read once.
    if args.paths.iter().filter(|p| *p == "-").count() > 1 {
        return Err(CliError::Usage(
            "standard input (-) can only be given once".into(),
        ));
    }
    let files = collect_files(&args.paths)?;
    if files.is_empty() {
        return Err(CliError::Failure("no .dm files found".into()));
    }

    let (mut errors, mut warnings) = (0, 0);
    for path in &files {
        let source = read_source(path, stdin)?;
        let (_, problems) = check_source(&source);
        let (e, w) = report(out, display(path), &source, &problems)?;
        errors += e;
        warnings += w;
    }

    writeln!(
        out,
        "checked {} file(s): {errors} error(s), {warnings} warning(s)",
        files.len()
    )?;
    let failed = errors > 0 || (args.has("--deny-warnings") && warnings > 0);
    Ok(if failed { EXIT_PROBLEMS } else { EXIT_OK })
}

/// `docmark html <file>`
pub fn html(
    args: &[String],
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, CliError> {
    let args = parse_args(args, &["--fragment"], true)?;
    let path = single_path(&args, "html")?;
    let source = read_source(path, stdin)?;

    let (doc, problems) = check_source(&source);
    // Problems go to the error stream so they never mix into the HTML.
    let (errors, _) = report(err, display(path), &source, &problems)?;

    let options = HtmlOptions {
        standalone: !args.has("--fragment"),
    };
    let page = render_html_with(&doc, &options);
    match &args.output {
        Some(file) => fs::write(file, page)
            .map_err(|e| CliError::Failure(format!("cannot write {file}: {e}")))?,
        None => out.write_all(page.as_bytes())?,
    }
    // The page is produced even when there are errors, but the exit code says so.
    Ok(if errors > 0 { EXIT_PROBLEMS } else { EXIT_OK })
}

/// `docmark ast <file>`
pub fn ast(
    args: &[String],
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, CliError> {
    let args = parse_args(args, &["--compact"], false)?;
    let path = single_path(&args, "ast")?;
    let source = read_source(path, stdin)?;

    let (doc, problems) = check_source(&source);
    let (errors, _) = report(err, display(path), &source, &problems)?;

    let written = if args.has("--compact") {
        serde_json::to_writer(&mut *out, &doc)
    } else {
        serde_json::to_writer_pretty(&mut *out, &doc)
    };
    written.map_err(|e| CliError::Io(e.into()))?;
    writeln!(out)?;
    Ok(if errors > 0 { EXIT_PROBLEMS } else { EXIT_OK })
}

/// `docmark explain [CODE]`
pub fn explain(args: &[String], out: &mut dyn Write) -> Result<u8, CliError> {
    let args = parse_args(args, &[], false)?;
    match args.paths.as_slice() {
        [] => {
            writeln!(
                out,
                "Error codes (run `docmark explain CODE` for details):\n"
            )?;
            for code in Code::ALL {
                writeln!(out, "  {code}  {}", code.title())?;
            }
        }
        [name] => {
            let code = Code::from_name(name).ok_or_else(|| {
                CliError::Usage(format!(
                    "unknown error code `{name}`; run `docmark explain` to list them"
                ))
            })?;
            writeln!(out, "{code}: {}\n\n{}", code.title(), code.explanation())?;
        }
        _ => return Err(CliError::Usage("`explain` takes at most one code".into())),
    }
    Ok(EXIT_OK)
}
