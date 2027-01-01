//! The commands: `check`, `html`, `ast` and `explain`.

use crate::{CliError, EXIT_FAILURE, EXIT_OK, EXIT_PROBLEMS};
use docmark_core::{
    check as check_source, format_docmark, import_markdown, render_html_with, Code, Diagnostic,
    HtmlOptions,
};
use docmark_core::{LineIndex, Severity};
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------
// Command-line parsing (hand-written: no dependencies needed)
// ---------------------------------------------------------------------

/// What the user typed after the command name.
struct Args {
    /// Files and folders (`-` means standard input).
    paths: Vec<OsString>,
    /// Flags such as `--fragment`.
    flags: Vec<&'static str>,
    /// The value of `-o` / `--output`.
    output: Option<PathBuf>,
}

impl Args {
    fn has(&self, flag: &str) -> bool {
        self.flags.contains(&flag)
    }
}

/// Split `args` into paths, flags and `--output`. Only `flags` are accepted
/// as options; anything else starting with `-` is a usage error.
fn parse_args(
    args: &[OsString],
    flags: &'static [&'static str],
    takes_output: bool,
) -> Result<Args, CliError> {
    let mut parsed = Args {
        paths: Vec::new(),
        flags: Vec::new(),
        output: None,
    };
    let mut iter = args.iter();
    let mut only_paths = false; // after `--`, everything is a path
    while let Some(arg) = iter.next() {
        if only_paths || arg == OsStr::new("-") {
            parsed.paths.push(arg.clone());
            continue;
        }
        let Some(text) = arg.to_str() else {
            parsed.paths.push(arg.clone());
            continue;
        };
        if !text.starts_with('-') {
            parsed.paths.push(arg.clone());
            continue;
        }
        match text {
            "--" => only_paths = true,
            "-h" | "--help" => return Err(CliError::Help),
            "-o" | "--output" if takes_output => {
                let value = iter
                    .next()
                    .ok_or_else(|| CliError::Usage(format!("`{text}` needs a file name")))?;
                parsed.output = Some(PathBuf::from(value));
            }
            flag => {
                if let Some(&known) = flags.iter().find(|&&f| f == flag) {
                    parsed.flags.push(known);
                } else {
                    return Err(CliError::Usage(format!("unknown option `{flag}`")));
                }
            }
        }
    }
    Ok(parsed)
}

/// The one file a command works on.
fn single_path<'a>(args: &'a Args, command: &str) -> Result<&'a Path, CliError> {
    match args.paths.as_slice() {
        [path] => Ok(Path::new(path)),
        _ => Err(CliError::Usage(format!(
            "`{command}` needs exactly one file (or - for standard input)"
        ))),
    }
}

// ---------------------------------------------------------------------
// Reading input and reporting problems
// ---------------------------------------------------------------------

/// How a path is shown in messages.
fn display(path: &Path) -> String {
    if path == Path::new("-") {
        "<stdin>".to_string()
    } else {
        path.to_string_lossy().into_owned()
    }
}

/// Escape control characters (C0, DEL, C1) and Unicode bidi overrides/isolates
/// so untrusted names and messages cannot manipulate terminal output.
pub(crate) fn sanitize_terminal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let code = c as u32;
        if code <= 0x1F || (0x7F..=0x9F).contains(&code) {
            out.push_str(&format!("\\x{code:02x}"));
        } else if (0x202A..=0x202E).contains(&code) || (0x2066..=0x2069).contains(&code) {
            out.push_str(&format!("\\u{{{code:04x}}}"));
        } else {
            out.push(c);
        }
    }
    out
}

/// Treat `BrokenPipe` as non-fatal so `check` still counts errors and returns
/// the right exit code when piped into commands like `head`.
fn ignore_pipe(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}

/// The largest source the core accepts: its spans are 32-bit.
const MAX_SOURCE: u64 = u32::MAX as u64;

/// Read a whole file (or standard input) as UTF-8 text.
fn read_source(path: &Path, stdin: &mut dyn Read) -> Result<String, CliError> {
    read_limited(path, stdin, MAX_SOURCE)
}

/// Like [`read_source`], with the size limit as a parameter. The limit is
/// checked before the data is loaded, so a huge file is refused without
/// filling the computer's memory.
fn read_limited(path: &Path, stdin: &mut dyn Read, limit: u64) -> Result<String, CliError> {
    let too_large = || {
        CliError::Failure(format!(
            "{}: file is too large (the limit is {limit} bytes)",
            display(path)
        ))
    };
    let mut bytes = Vec::new();
    if path == Path::new("-") {
        // Read at most one byte past the limit, which is enough to notice.
        Read::take(&mut *stdin, limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| CliError::Failure(format!("cannot read standard input: {e}")))?;
    } else {
        let cannot =
            |e: io::Error| CliError::Failure(format!("cannot read {}: {e}", display(path)));
        if fs::metadata(path).map_err(cannot)?.len() > limit {
            return Err(too_large());
        }
        // `take` as well: the file could grow between the check and the read.
        fs::File::open(path)
            .map_err(cannot)?
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(cannot)?;
    }
    if bytes.len() as u64 > limit {
        return Err(too_large());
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
    let safe_name = sanitize_terminal(name);
    let (mut errors, mut warnings) = (0, 0);
    for problem in problems {
        let rendered = sanitize_terminal(&problem.render(&index));
        ignore_pipe(writeln!(out, "{safe_name}:{rendered}"))?;
        match problem.severity {
            Severity::Error => errors += 1,
            Severity::Warning => warnings += 1,
        }
    }
    Ok((errors, warnings))
}

/// Expand files and folders into a list of files, folders in sorted order.
/// Anything that cannot be read is described in `unreadable` instead of
/// being skipped silently.
fn collect_files(
    paths: &[OsString],
    unreadable: &mut Vec<String>,
) -> Result<Vec<PathBuf>, CliError> {
    let mut files = Vec::new();
    for raw in paths {
        let path = Path::new(raw);
        if path == Path::new("-") {
            files.push(path.to_path_buf());
            continue;
        }
        let meta =
            fs::metadata(path).map_err(|e| CliError::Failure(format!("{}: {e}", display(path))))?;
        if meta.is_dir() {
            walk(path, &mut files, unreadable);
        } else {
            // A file named on purpose is checked whatever its extension.
            files.push(path.to_path_buf());
        }
    }
    Ok(files)
}

/// Add every `.dmk` file below `dir`. Symbolic links are not followed, so
/// a link loop cannot cause endless searching.
fn walk(dir: &Path, files: &mut Vec<PathBuf>, unreadable: &mut Vec<String>) {
    let listing = match fs::read_dir(dir) {
        Ok(listing) => listing,
        Err(e) => {
            unreadable.push(format!("cannot read folder {}: {e}", dir.display()));
            return;
        }
    };
    let mut entries: Vec<PathBuf> = Vec::new();
    for entry in listing {
        match entry {
            Ok(entry) => entries.push(entry.path()),
            Err(e) => unreadable.push(format!("cannot read an entry of {}: {e}", dir.display())),
        }
    }
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let kind = match fs::symlink_metadata(&path) {
            Ok(meta) => meta.file_type(),
            Err(e) => {
                unreadable.push(format!("cannot read {}: {e}", path.display()));
                continue;
            }
        };
        if kind.is_dir() {
            if !name.starts_with('.') && name != "target" && name != "node_modules" {
                walk(&path, files, unreadable);
            }
        } else if kind.is_file()
            && path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("dmk"))
        {
            files.push(path);
        }
    }
}

// ---------------------------------------------------------------------
// The commands
// ---------------------------------------------------------------------

/// `docmark check <path>...`
pub fn check(
    args: &[OsString],
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, CliError> {
    let args = parse_args(args, &["--deny-warnings"], false)?;
    if args.paths.is_empty() {
        return Err(CliError::Usage(
            "`check` needs at least one file or folder (or - for standard input)".into(),
        ));
    }
    // Standard input can only be read once.
    if args
        .paths
        .iter()
        .filter(|p| p.as_os_str() == OsStr::new("-"))
        .count()
        > 1
    {
        return Err(CliError::Usage(
            "standard input (-) can only be given once".into(),
        ));
    }
    let mut unreadable = Vec::new();
    let files = collect_files(&args.paths, &mut unreadable)?;
    for message in &unreadable {
        writeln!(err, "error: {}", sanitize_terminal(message))?;
    }
    if files.is_empty() {
        // Unreadable entries were already reported above; do not add a
        // second, misleading "no files" message on top of them.
        if !unreadable.is_empty() {
            return Ok(EXIT_FAILURE);
        }
        return Err(CliError::Failure("no .dmk files found".into()));
    }

    let (mut errors, mut warnings) = (0, 0);
    for path in &files {
        let source = match read_source(path, stdin) {
            Ok(source) => source,
            // Report it, keep checking the others, and fail at the end.
            Err(CliError::Failure(message)) => {
                writeln!(err, "error: {}", sanitize_terminal(&message))?;
                unreadable.push(message);
                continue;
            }
            Err(other) => return Err(other),
        };
        let (_, problems) = check_source(&source);
        let (e, w) = report(out, &display(path), &source, &problems)?;
        errors += e;
        warnings += w;
    }

    ignore_pipe(writeln!(
        out,
        "checked {} file(s): {errors} error(s), {warnings} warning(s)",
        files.len()
    ))?;
    // Something that could not be read means the check is incomplete: exit 2.
    if !unreadable.is_empty() {
        return Ok(EXIT_FAILURE);
    }
    let failed = errors > 0 || (args.has("--deny-warnings") && warnings > 0);
    Ok(if failed { EXIT_PROBLEMS } else { EXIT_OK })
}

fn is_same_file(a: &Path, b: &Path) -> bool {
    if let (Ok(ca), Ok(cb)) = (fs::canonicalize(a), fs::canonicalize(b)) {
        if ca == cb {
            return true;
        }
    }
    #[cfg(unix)]
    if let (Ok(ma), Ok(mb)) = (fs::metadata(a), fs::metadata(b)) {
        use std::os::unix::fs::MetadataExt;
        return ma.dev() == mb.dev() && ma.ino() == mb.ino();
    }
    false
}

/// `docmark html <file>`
pub fn html(
    args: &[OsString],
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, CliError> {
    let args = parse_args(args, &["--fragment"], true)?;
    let path = single_path(&args, "html")?;
    if let Some(file) = &args.output {
        if path != Path::new("-") && is_same_file(path, file) {
            return Err(CliError::Failure(
                "output would overwrite the input file".into(),
            ));
        }
    }
    let source = read_source(path, stdin)?;

    let (doc, problems) = check_source(&source);
    // Problems go to the error stream so they never mix into the HTML.
    let (errors, _) = report(err, &display(path), &source, &problems)?;

    let options = HtmlOptions {
        standalone: !args.has("--fragment"),
    };
    let page = render_html_with(&doc, &options);
    match &args.output {
        Some(file) => fs::write(file, page)
            .map_err(|e| CliError::Failure(format!("cannot write {}: {e}", file.display())))?,
        None => {
            if let Err(e) = out.write_all(page.as_bytes()) {
                if e.kind() != io::ErrorKind::BrokenPipe {
                    return Err(CliError::Io(e));
                }
            }
        }
    }
    // The page is produced even when there are errors, but the exit code says so.
    Ok(if errors > 0 { EXIT_PROBLEMS } else { EXIT_OK })
}

/// `docmark ast <file>`
pub fn ast(
    args: &[OsString],
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, CliError> {
    let args = parse_args(args, &["--compact"], false)?;
    let path = single_path(&args, "ast")?;
    let source = read_source(path, stdin)?;

    let (doc, problems) = check_source(&source);
    let (errors, _) = report(err, &display(path), &source, &problems)?;

    let written = if args.has("--compact") {
        serde_json::to_writer(&mut *out, &doc)
    } else {
        serde_json::to_writer_pretty(&mut *out, &doc)
    };
    if let Err(e) = written {
        let io_err: io::Error = e.into();
        if io_err.kind() != io::ErrorKind::BrokenPipe {
            return Err(CliError::Io(io_err));
        }
    } else {
        ignore_pipe(writeln!(out))?;
    }
    Ok(if errors > 0 { EXIT_PROBLEMS } else { EXIT_OK })
}

/// `docmark explain [CODE]`
pub fn explain(args: &[OsString], out: &mut dyn Write) -> Result<u8, CliError> {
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
            let text = name.to_string_lossy();
            let code = Code::from_name(&text).ok_or_else(|| {
                CliError::Usage(format!(
                    "unknown error code `{text}`; run `docmark explain` to list them"
                ))
            })?;
            writeln!(out, "{code}: {}\n\n{}", code.title(), code.explanation())?;
        }
        _ => return Err(CliError::Usage("`explain` takes at most one code".into())),
    }
    Ok(EXIT_OK)
}

/// `docmark import <file> [-o <file>]`
pub fn import(
    args: &[OsString],
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    _err: &mut dyn Write,
) -> Result<u8, CliError> {
    let args = parse_args(args, &[], true)?;
    let path = single_path(&args, "import")?;
    if let Some(file) = &args.output {
        if path != Path::new("-") && is_same_file(path, file) {
            return Err(CliError::Failure(
                "output would overwrite the input file".into(),
            ));
        }
    }
    let source = read_source(path, stdin)?;
    let converted = import_markdown(&source);
    match &args.output {
        Some(file) => fs::write(file, converted)
            .map_err(|e| CliError::Failure(format!("cannot write {}: {e}", file.display())))?,
        None => {
            if let Err(e) = out.write_all(converted.as_bytes()) {
                if e.kind() != io::ErrorKind::BrokenPipe {
                    return Err(CliError::Io(e));
                }
            }
        }
    }
    Ok(EXIT_OK)
}

/// `docmark fmt <path>... [--check]`
pub fn fmt(
    args: &[OsString],
    stdin: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, CliError> {
    let args = parse_args(args, &["--check"], false)?;
    if args.paths.is_empty() {
        return Err(CliError::Usage(
            "`fmt` needs at least one file or folder (or - for standard input)".into(),
        ));
    }
    if args
        .paths
        .iter()
        .filter(|p| p.as_os_str() == OsStr::new("-"))
        .count()
        > 1
    {
        return Err(CliError::Usage(
            "standard input (-) can only be given once".into(),
        ));
    }

    let check_only = args.has("--check");
    let mut unreadable = Vec::new();
    let files = collect_files(&args.paths, &mut unreadable)?;
    for message in &unreadable {
        writeln!(err, "error: {}", sanitize_terminal(message))?;
    }
    if files.is_empty() {
        if !unreadable.is_empty() {
            return Ok(EXIT_FAILURE);
        }
        return Err(CliError::Failure("no .dmk files found".into()));
    }

    let mut changed = 0usize;
    for path in &files {
        let source = match read_source(path, stdin) {
            Ok(source) => source,
            Err(CliError::Failure(message)) => {
                writeln!(err, "error: {}", sanitize_terminal(&message))?;
                unreadable.push(message);
                continue;
            }
            Err(other) => return Err(other),
        };
        let formatted = format_docmark(&source);
        let is_stdin = path == Path::new("-");
        if is_stdin {
            if check_only {
                if formatted != source {
                    changed += 1;
                    ignore_pipe(writeln!(err, "would reformat: <stdin>"))?;
                }
            } else if let Err(e) = out.write_all(formatted.as_bytes()) {
                if e.kind() != io::ErrorKind::BrokenPipe {
                    return Err(CliError::Io(e));
                }
            }
            continue;
        }
        if formatted != source {
            changed += 1;
            if check_only {
                ignore_pipe(writeln!(
                    err,
                    "would reformat: {}",
                    sanitize_terminal(&display(path))
                ))?;
            } else {
                fs::write(path, formatted).map_err(|e| {
                    CliError::Failure(format!("cannot write {}: {e}", path.display()))
                })?;
            }
        }
    }

    if !unreadable.is_empty() {
        return Ok(EXIT_FAILURE);
    }
    Ok(if check_only && changed > 0 {
        EXIT_PROBLEMS
    } else {
        EXIT_OK
    })
}

#[cfg(test)]
mod tests {
    //! Unit tests for private helpers; everything else is tested in `tests/`.
    use super::*;

    #[test]
    fn size_limit_is_checked_for_standard_input() {
        let mut ok: &[u8] = b"12345";
        assert_eq!(read_limited(Path::new("-"), &mut ok, 5).unwrap(), "12345");
        let mut big: &[u8] = b"123456";
        assert!(matches!(
            read_limited(Path::new("-"), &mut big, 5),
            Err(CliError::Failure(m)) if m.contains("too large")
        ));
    }

    #[test]
    fn size_limit_is_checked_for_files_before_reading() {
        let path = std::env::temp_dir().join(format!("docmark-limit-{}.dmk", std::process::id()));
        fs::write(&path, "123456").expect("write file");
        let mut none: &[u8] = b"";
        assert!(read_limited(&path, &mut none, 6).is_ok());
        let refused = read_limited(&path, &mut none, 5);
        let _ = fs::remove_file(&path);
        assert!(matches!(refused, Err(CliError::Failure(m)) if m.contains("too large")));
    }

    #[test]
    fn sanitize_terminal_escapes_control_ansi_and_bidi_sequences() {
        let dirty = "a\x1b[31mred\x07\r\n\x7f\u{009b}2J\u{202e}txt\u{2066}.dmk";
        let clean = sanitize_terminal(dirty);
        assert_eq!(
            clean,
            r"a\x1b[31mred\x07\x0d\x0a\x7f\x9b2J\u{202e}txt\u{2066}.dmk"
        );
        assert!(clean.chars().all(|c| {
            let code = c as u32;
            code > 0x1F
                && !(0x7F..=0x9F).contains(&code)
                && !(0x202A..=0x202E).contains(&code)
                && !(0x2066..=0x2069).contains(&code)
        }));
    }

    struct BrokenPipeWriter;

    impl Write for BrokenPipeWriter {
        fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "broken pipe"))
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "broken pipe"))
        }
    }

    #[test]
    fn broken_pipe_preserves_problem_exit_code() {
        let path = std::env::temp_dir().join(format!("docmark-pipe-{}.dmk", std::process::id()));
        fs::write(&path, ":::unknown\nhi\n:::\n").expect("write file");
        let args = vec![path.clone().into_os_string()];
        let mut stdin: &[u8] = b"";
        let mut err = Vec::new();
        let code =
            check(&args, &mut stdin, &mut BrokenPipeWriter, &mut err).expect("should finish");
        let _ = fs::remove_file(&path);
        assert_eq!(code, EXIT_PROBLEMS);
    }

    #[test]
    fn html_refuses_to_overwrite_input_file() {
        let path = std::env::temp_dir().join(format!("docmark-same-{}.dmk", std::process::id()));
        fs::write(&path, "# Hi\n").expect("write file");
        let os = path.clone().into_os_string();
        let args = vec![os.clone(), OsString::from("-o"), os];
        let mut stdin: &[u8] = b"";
        let mut out = Vec::new();
        let mut err = Vec::new();
        let result = html(&args, &mut stdin, &mut out, &mut err);
        let content = fs::read_to_string(&path).expect("read file");
        let _ = fs::remove_file(&path);
        assert!(matches!(
            result,
            Err(CliError::Failure(m)) if m.contains("overwrite")
        ));
        assert_eq!(content, "# Hi\n");
    }

    #[test]
    fn check_sanitizes_read_error_messages() {
        let dirty_name = OsString::from(format!("missing-\x1b[31mred-{}.dmk", std::process::id()));
        let args = vec![dirty_name];
        let mut stdin: &[u8] = b"";
        let mut out = Vec::new();
        let mut err = Vec::new();
        let res = check(&args, &mut stdin, &mut out, &mut err);
        if let Err(CliError::Failure(msg)) = res {
            let safe = sanitize_terminal(&msg);
            assert!(safe.contains(r"\x1b[31m"));
            assert!(!safe.contains('\x1b'));
        } else {
            panic!("expected failure for missing file");
        }
    }
}
