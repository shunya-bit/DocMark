# DocMark

A document format (`.dm`) and compiler written in Rust.

## Status

Milestone 2 of 6 is done: DocMark can **read and validate** `.dm` files.
It cannot produce output yet.

| Done | Not yet |
|------|---------|
| Lexer, block parser, inline parser | HTML output (next) |
| Document tree (AST) with source positions | `docmark` command-line commands |
| Errors with codes and line numbers | JSON export, WebAssembly, VS Code extension |
| Validator (duplicate heading ids) | Images and blockquotes |

## What a `.dm` file looks like

    @meta {
    title: "Getting started"
    tags: ["intro", "guide"]
    }

    # Welcome {#welcome}

    Some **bold**, some *italic*, `code` and a [link](https://example.com).

    - A list
      - with a nested item

    :::callout [type="tip" title="Save often"]
    Callouts hold other blocks.
    :::

    :::table
    | Name | Role |
    | Ada  | Engineer |
    :::

    :::code [lang="rust"]
    fn main() {}
    :::

Block types: `code`, `math`, `callout` (`info`, `tip`, `warning`, `danger`),
`table` and `columns` (separated by `+++`). A longer fence such as `::::`
can wrap a shorter one. The full rules are in [`spec/grammar.ebnf`](spec/grammar.ebnf)
and every error code is listed in [`spec/errors.md`](spec/errors.md).

## Using the library

    let source = std::fs::read_to_string("notes.dm")?;
    let (document, problems) = docmark_core::check(&source);

    let index = docmark_core::LineIndex::new(&source);
    for problem in &problems {
        println!("{}", problem.render(&index)); // 3:1: error[DM010]: Unclosed block
    }

`check` always returns a usable document, even when there are problems.

## Layout

| Path                  | Contents                                   |
|-----------------------|--------------------------------------------|
| `crates/docmark-core` | The engine: lexer, parsers, tree, validator |
| `crates/docmark-cli`  | The `docmark` program (placeholder)         |
| `tests/suite/`        | All test code                               |
| `tests/valid/`        | `.dm` files that must produce no problems   |
| `tests/invalid/`      | `.dm` files named `DMxxx_*.dm`, which must report that code |
| `spec/`               | Grammar and error codes                     |

## Development

Run these before every commit (CI runs the same checks):

    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
    cargo doc --workspace --no-deps --locked

Every bug fix needs a test in `tests/suite/regression_tests.rs`.
To cover a new kind of mistake, add a file such as `tests/invalid/DM020_my_case.dm`.

## License

MIT
