//! Binary entry point for the `docmark-lsp` language server.

fn main() {
    match docmark_lsp::run_stdio() {
        // Per the LSP specification, exit with code 0 after a clean shutdown
        // request and non-zero if `exit` arrived without `shutdown`.
        Ok(true) => std::process::exit(0),
        Ok(false) => std::process::exit(1),
        Err(err) => {
            eprintln!("docmark-lsp: {err}");
            std::process::exit(1);
        }
    }
}
