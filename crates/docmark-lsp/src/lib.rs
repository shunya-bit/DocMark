//! Language Server Protocol (LSP) server for DocMark (`.dmk`) documents.
//!
//! This crate exposes a reusable library (`docmark_lsp`) and a thin binary
//! (`docmark-lsp`) that communicate over standard input and output using
//! JSON-RPC 2.0 messages with `Content-Length` framing.
//!
//! Supported features:
//! - Live diagnostics (`textDocument/publishDiagnostics`) with stable `DMxxx` codes
//! - Hierarchical document outline (`textDocument/documentSymbol`)
//! - Hover information (`textDocument/hover`) for diagnostics, links, images, headings,
//!   callouts, and code blocks
//! - Go to definition (`textDocument/definition`) for heading `#id` anchors
//! - Find references (`textDocument/references`) for heading `#id` anchors
//! - Rename (`textDocument/rename`) for heading `{#id}` declarations and references
//! - Completion (`textDocument/completion`) for `:::`, `@meta`, and `(#id)` anchors

#![warn(missing_docs)]

pub mod features;
pub mod position;
pub mod protocol;
pub mod server;

pub use server::Server;

use std::io;

/// Run the DocMark language server over stdin and stdout until `exit` or EOF.
///
/// Returns `Ok(true)` if the client sent `shutdown` before `exit`, or
/// `Ok(false)` if the server terminated without a preceding `shutdown`.
pub fn run_stdio() -> io::Result<bool> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = io::BufReader::new(stdin.lock());
    let mut writer = io::BufWriter::new(stdout.lock());
    let mut server = Server::new();
    server.run(&mut reader, &mut writer)?;
    Ok(server.shutdown_requested())
}
