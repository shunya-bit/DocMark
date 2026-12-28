# DocMark

[![CI](https://github.com/shunya-bit/DocMark/actions/workflows/ci.yml/badge.svg)](https://github.com/shunya-bit/DocMark/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/shunya-bit/DocMark)](https://github.com/shunya-bit/DocMark/releases/latest)
[![crates.io](https://img.shields.io/crates/v/docmark-cli.svg?label=docmark-cli)](https://crates.io/crates/docmark-cli)
[![crates.io](https://img.shields.io/crates/v/docmark-core.svg?label=docmark-core)](https://crates.io/crates/docmark-core)
[![crates.io](https://img.shields.io/crates/v/docmark-lsp.svg?label=docmark-lsp)](https://crates.io/crates/docmark-lsp)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A **strict, predictable markup language** (`.dmk`) and toolchain written in Rust — with a CLI, safe HTML renderer, and Language Server Protocol (LSP) server.

Unlike Markdown, DocMark reports real errors with exact line and column numbers (`DM001`–`DM050`) and warns on common Markdown habits (`DM060`) instead of silently misrendering your document.

## Install

**Linux / macOS:**
```sh
curl -fsSL https://github.com/shunya-bit/DocMark/releases/latest/download/install.sh | sh
```

**Windows (PowerShell):**
```powershell
irm https://github.com/shunya-bit/DocMark/releases/latest/download/install.ps1 | iex
```

**Cargo (crates.io):**
```sh
cargo install docmark-cli docmark-lsp
```

Prebuilt archives and `.deb`, `.rpm`, and Arch `.pkg.tar.zst` packages are available on the [Releases](https://github.com/shunya-bit/DocMark/releases/latest) page.

## Quick Start

```sh
docmark check notes.dmk               # Validate a file or directory
docmark html notes.dmk -o page.html   # Render a standalone, CSP-protected HTML page
docmark ast notes.dmk                 # Print the JSON document tree
docmark explain DM060                 # Explain any diagnostic code
```

Exit codes: `0` clean, `1` document problems found, `2` usage or I/O error. See [`spec/cli.md`](spec/cli.md) for all flags.

## What a `.dmk` File Looks Like

```text
@meta {
title: "Getting started"
tags: ["intro", "guide"]
}

# Welcome {#welcome}

Some **bold**, some *italic*, `code` and a [link](https://example.com).

- A list
  - with a nested item
- [x] and tasks, with ~~strikethrough~~ text

---

> A quote, which can hold **any** blocks.

:::callout [type="tip" title="Save often"]
Callouts hold other blocks.
:::

:::table
| Name | Role     |
|:-----|---------:|
| Ada  | Engineer |
:::

:::code [lang="rust"]
fn main() {}
:::
```

Block types: `code`, `math`, `callout` (`info`, `tip`, `warning`, `danger`), `table`, and `columns` (separated by `+++`). A longer fence such as `::::` wraps a shorter one.

## Editor Support (LSP)

`docmark-lsp` provides live diagnostics, go-to-definition, find references, rename, document symbols, hover, and completion.

Setup snippets for Neovim/LazyVim, Helix, and Zed are in [`crates/docmark-lsp/README.md`](crates/docmark-lsp/README.md).

## Using the Library

Add `docmark-core` to your `Cargo.toml`:

```rust
let source = std::fs::read_to_string("notes.dmk")?;
let (document, problems) = docmark_core::check(&source);

let index = docmark_core::LineIndex::new(&source);
for problem in &problems {
    println!("{}", problem.render(&index)); // 3:1: error[DM010]: Unclosed block
}

use docmark_core::{render_html_with, HtmlOptions};
let page = render_html_with(&document, &HtmlOptions { standalone: true });
```

`check` always returns a usable document, even when there are problems. Use `render_html(&document)` for an HTML body fragment. All HTML escaping and URL/CSP rules are documented in [`spec/html.md`](spec/html.md).

## Status & Roadmap

| Shipped (`v0.1.0`) | Coming in `v0.2.0`+ |
|--------------------|---------------------|
| Lexer, block/inline parser with exact source spans | Formatter (`docmark fmt` / `--check`) |
| Document tree (AST) with JSON serialization | Markdown importer (`docmark import`) |
| Diagnostics (`DM001`–`DM060`) & validator | Conformance test suite |
| Safe HTML renderer (escaped, URL-filtered, CSP) | Richer diagnostics & non-UTF-8 CLI filenames |
| CLI (`check`, `html`, `ast`, `explain`) | Footnotes, inline math, automatic heading IDs |
| LSP server (`docmark-lsp`) & cross-platform packages | |

See [`docs/roadmap.md`](docs/roadmap.md) for the full plan.

## Documentation

| Read | For |
|------|-----|
| [`docs/syntax.md`](docs/syntax.md) | Every construct, with examples and a guide for Markdown users |
| [`docs/ast.md`](docs/ast.md) | The JSON document tree, node by node |
| [`docs/roadmap.md`](docs/roadmap.md) | Where the project is and what's next |
| [`spec/grammar.ebnf`](spec/grammar.ebnf) | The formal grammar |
| [`spec/errors.md`](spec/errors.md) | Every error code (or run `docmark explain DM010`) |
| [`spec/html.md`](spec/html.md) | HTML rendering and security rules |
| [`spec/cli.md`](spec/cli.md) | Commands, options, and exit codes |
| [`crates/docmark-lsp/README.md`](crates/docmark-lsp/README.md) | LSP setup for Neovim/LazyVim, Helix, and Zed |
| [`SECURITY.md`](SECURITY.md) | Security guarantees and reporting vulnerabilities |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | Code layout and contributor checklist |
| [`CHANGELOG.md`](CHANGELOG.md) | Release history |

## Repository Layout

| Path | Contents |
|------|----------|
| `crates/docmark-core` | Lexer, parsers, AST, validator, habit linter, HTML renderer |
| `crates/docmark-cli` | The `docmark` CLI (`src/lib.rs` holds the logic) |
| `crates/docmark-lsp` | The `docmark-lsp` Language Server Protocol server |
| `tests/suite/` | Integration tests (`tests/lib.rs` has shared helpers) |
| `tests/valid/` | Valid `.dmk` fixtures with golden `.html` outputs |
| `tests/invalid/` | Invalid `DMxxx_*.dmk` fixtures verifying each error code |
| `spec/`, `docs/` | Grammar, error codes, HTML/CLI specs, syntax guide |

## Development

Run these before every commit (CI runs the same checks):

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
```

CI uses `--locked`, so commit `Cargo.lock` whenever dependencies change. See [`CONTRIBUTING.md`](CONTRIBUTING.md) for full guidelines.

## License

[MIT](LICENSE)
