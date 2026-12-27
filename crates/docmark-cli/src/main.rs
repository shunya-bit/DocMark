//! The `docmark` program. All the work happens in `docmark_cli::run`.

use std::io::{self, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    // `args_os` plus lossy conversion never panics on odd file names.
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();

    // Buffer standard output: HTML can be large.
    let mut out = io::BufWriter::new(io::stdout().lock());
    let code = docmark_cli::run(
        &args,
        &mut io::stdin().lock(),
        &mut out,
        &mut io::stderr().lock(),
    );

    if let Err(e) = out.flush() {
        if e.kind() != io::ErrorKind::BrokenPipe {
            eprintln!("error: cannot write output: {e}");
            return ExitCode::from(docmark_cli::EXIT_FAILURE);
        }
    }
    ExitCode::from(code)
}
