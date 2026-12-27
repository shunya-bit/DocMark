# docmark-lsp

Language Server Protocol (LSP) server for [DocMark](https://github.com/shunya-bit/DocMark) (`.dmk`) documents.

It communicates over standard input and output using JSON-RPC 2.0 with `Content-Length` framing, and exposes both the
`docmark-lsp` binary and the reusable `docmark_lsp` library.

## Features

- Live diagnostics (`textDocument/publishDiagnostics`) with stable `DMxxx` codes
- Hierarchical document outline (`textDocument/documentSymbol`)
- Hover information (`textDocument/hover`) for diagnostics, links, images, headings, callouts, and code blocks
- Go to definition (`textDocument/definition`) and find references (`textDocument/references`) for heading `#id` anchors
- Rename (`textDocument/rename`) for heading `{#id}` declarations and references
- Completion (`textDocument/completion`) for `:::`, `@meta`, and `(#id)` anchors

Install it with `cargo install docmark-lsp` (the binary is called `docmark-lsp`).

This is an early preview (0.1). Full documentation is in the
[repository](https://github.com/shunya-bit/DocMark).

Licensed under the MIT license.
