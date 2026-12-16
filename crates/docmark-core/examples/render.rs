//! Temporary way to try the renderer until the real CLI arrives.
//!
//!     cargo run -p docmark-core --example render -- notes.dm > notes.html
//!     cargo run -p docmark-core --example render -- notes.dm --fragment
//!
//! Problems go to stderr, HTML goes to stdout. The exit code is 1 if the
//! file has errors (warnings alone are fine), and 2 if it cannot be read.

use docmark_core::{check, render_html_with, HtmlOptions, LineIndex, Severity};
use std::process::ExitCode;
use std::{env, fs};

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: render FILE.dm [--fragment]");
        return ExitCode::from(2);
    };
    let fragment = args.any(|arg| arg == "--fragment");

    let source = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            eprintln!("cannot read {path}: {error}");
            return ExitCode::from(2);
        }
    };

    let (doc, problems) = check(&source);
    let index = LineIndex::new(&source);
    for problem in &problems {
        eprintln!("{path}:{}", problem.render(&index));
    }

    let options = HtmlOptions {
        standalone: !fragment,
    };
    print!("{}", render_html_with(&doc, &options));

    if problems.iter().any(|p| p.severity == Severity::Error) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
