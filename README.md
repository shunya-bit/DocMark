# DocMark

A document format (`.dmk`) and toolchain written in Rust.

Unlike Markdown, DocMark reports errors (`DM001`–`DM031`) and warnings (`DM040`–`DM060`) with exact line and column numbers instead of silently misrendering your document.

## Status

DocMark `v0.1.0` is released: it can **read, validate, and render** `.dmk` files, includes the `docmark` command-line program, and ships the `docmark-lsp` language server. The plan for `0.2.0` and beyond is in [`docs/roadmap.md`](docs/roadmap.md).

| Done                                                                                                           | Planned next                                     |
| -------------------------------------------------------------------------------------------------------------- | ------------------------------------------------ |
| Lexer, block parser, inline parser (every node has an exact source span)                                       | Markdown importer (`docmark import`)             |
| Frozen document tree (AST v1), printable as JSON (`version: 1`)                                                | Formatter (`docmark fmt`, `--check`)             |
| Errors (`DM001`–`DM031`) and warnings (`DM040`–`DM060`), including line and inline Markdown-habit checks       | Data-driven conformance suite                    |
| Validator (duplicate ids, blocked links at the exact link, empty blocks)                                       | `docmark-workspace` library for multi-file notes |
| HTML output: escaped, unsafe links and images blocked, CSP header                                              | WebAssembly build and browser playground         |
| CLI: `check`, `html`, `ast`, `explain` (with terminal output sanitization)                                     | Footnotes, inline math, automatic heading ids    |
| Language server (`docmark-lsp`): diagnostics, outline, hover, go to definition, references, rename, completion | Optional `docmark update` self-updater           |
| Quotes, images, table alignment, blocks inside list items, `---`/`***`, `~~strikethrough~~`, task lists        |                                                  |

## What a `.dmk` file looks like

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

Block types: `code`, `math`, `callout` (`info`, `tip`, `warning`, `danger`),
`table` and `columns` (separated by `+++`). A longer fence such as `::::`
can wrap a shorter one.

## Documentation

| Read                                                           | For                                                                         |
| -------------------------------------------------------------- | --------------------------------------------------------------------------- |
| [`docs/syntax.md`](docs/syntax.md)                             | Every construct, with examples, and a guide for people coming from Markdown |
| [`docs/ast.md`](docs/ast.md)                                   | The frozen JSON document tree (schema version 1), node by node              |
| [`docs/roadmap.md`](docs/roadmap.md)                           | Where the project is, and the plan                                          |
| [`spec/grammar.ebnf`](spec/grammar.ebnf)                       | The formal grammar                                                          |
| [`spec/errors.md`](spec/errors.md)                             | Every error code (or run `docmark explain DM010`)                           |
| [`spec/html.md`](spec/html.md)                                 | How blocks become HTML, and the security rules                              |
| [`spec/cli.md`](spec/cli.md)                                   | Commands, options and exit codes                                            |
| [`crates/docmark-lsp/README.md`](crates/docmark-lsp/README.md) | LSP setup for Neovim/LazyVim, Helix, and Zed                                |
| [`SECURITY.md`](SECURITY.md)                                   | What DocMark guarantees, and how to report a problem                        |
| [`CONTRIBUTING.md`](CONTRIBUTING.md)                           | How the code is organised and what every change needs                       |
| [`CHANGELOG.md`](CHANGELOG.md)                                 | What changed                                                                |

## Installing

Prebuilt binaries for both `docmark` and `docmark-lsp` are published on
[GitHub Releases](https://github.com/shunya-bit/DocMark/releases) for Linux (`x86_64` musl, `.deb`, `.rpm`, Arch
`.pkg.tar.zst`), macOS (`x86_64` and `aarch64`), and Windows (`x86_64`), with SHA-256 checksums.

Linux and macOS:

```sh
curl -fsSL [https://github.com/shunya-bit/DocMark/releases/latest/download/install.sh](https://github.com/shunya-bit/DocMark/releases/latest/download/install.sh) | sh
```

Windows (PowerShell):

```powershell
irm [https://github.com/shunya-bit/DocMark/releases/latest/download/install.ps1](https://github.com/shunya-bit/DocMark/releases/latest/download/install.ps1) | iex
```

To update later, re-run the installer script or use your package manager.

From crates.io (with Rust installed):

```sh
cargo install docmark-cli docmark-lsp
```

From source:

```sh
cargo install --path crates/docmark-cli
cargo install --path crates/docmark-lsp
```

## The command line

```sh
docmark check tests/valid
docmark html tests/valid/showcase.dmk -o page.html
docmark ast tests/valid/showcase.dmk
docmark explain DM010
```

Or run without installing via `cargo run -p docmark-cli -- check tests/valid`.
Open `page.html` in a browser to see the result. All commands, options and exit codes are in
[`spec/cli.md`](spec/cli.md).

## Editor support (`docmark-lsp`)

`docmark-lsp` implements the Language Server Protocol over standard input and output (`Content-Length` framing). It
provides live diagnostics, document outline, hover cards, go to definition, find references, rename for `{#id}`
anchors, and completions for `:::`, `@meta`, and `(#id)`. See
[`crates/docmark-lsp/README.md`](crates/docmark-lsp/README.md).

## Using the library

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

`check` always returns a usable document, even when there are problems.
Use `render_html(&document)` instead for just the body, to embed in your own page.
How each block becomes HTML, and the security rules, are in [`spec/html.md`](spec/html.md).

## Layout

| Path                  | Contents                                                               |
| --------------------- | ---------------------------------------------------------------------- |
| `crates/docmark-core` | The engine: lexer, parsers, tree, validator, HTML renderer             |
| `crates/docmark-cli`  | The `docmark` program (`src/lib.rs` holds the logic)                   |
| `crates/docmark-lsp`  | The `docmark-lsp` language server and library                          |
| `tests/suite/`        | Workspace test code (`tests/lib.rs` has shared helpers)                |
| `tests/valid/`        | `.dmk` files that must produce no problems, each with a golden `.html` |
| `tests/invalid/`      | `.dmk` files named `DMxxx_*.dmk`, which must report that code          |
| `spec/`, `docs/`      | Grammar, error codes, HTML and CLI rules, syntax reference             |

## Development

Run these before every commit (CI runs the same checks):

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
```

CI uses `--locked`, so `Cargo.lock` must be committed. After adding or changing a dependency,
run `cargo build` once and commit the updated `Cargo.lock`.

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for the full checklist. Every bug fix needs a test in
`tests/suite/regression_tests.rs`.
To cover a new kind of mistake, add a file such as `tests/invalid/DM020_my_case.dmk`.
After an intended change to the HTML output, refresh the golden files with
`UPDATE_GOLDEN=1 cargo test --test html` and review the diff.

## License

MIT
