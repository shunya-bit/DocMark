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

## Editor setup

### LazyVim / Neovim (`~/.config/nvim/lua/plugins/docmark.lua`)

```lua
vim.filetype.add({ extension = { dmk = "docmark" } })

vim.api.nvim_create_autocmd("FileType", {
  pattern = "docmark",
  callback = function(args)
    vim.bo[args.buf].syntax = "markdown"
    local root = vim.fs.root(args.buf, { ".git", "Cargo.toml" })
      or vim.fs.dirname(vim.api.nvim_buf_get_name(args.buf))
    vim.lsp.start({ name = "docmark-lsp", cmd = { "docmark-lsp" }, root_dir = root })
  end,
})

return {}
```

### Helix (`~/.config/helix/languages.toml`)

```toml
[[language]]
name = "docmark"
scope = "source.docmark"
file-types = ["dmk"]
language-servers = ["docmark-lsp"]

[language-server.docmark-lsp]
command = "docmark-lsp"
```

### Zed (`settings.json`)

```json
{
  "file_types": {
    "DocMark": ["dmk"]
  },
  "lsp": {
    "docmark-lsp": {
      "binary": { "path": "docmark-lsp" }
    }
  }
}
```

Install it with `cargo install docmark-lsp` (the binary is called `docmark-lsp`).

This is an early preview (0.1). Full documentation is in the
[repository](https://github.com/shunya-bit/DocMark).

Licensed under the MIT license.
