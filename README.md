# DocMark

A document format (`.dm`) and compiler written in Rust.

## Status

Milestone 3 of 6 is done: DocMark can **read, validate and render** `.dm` files
as safe HTML. The `docmark` command-line program is the next step.

| Done | Not yet |
|------|---------|
| Lexer, block parser, inline parser | `docmark` command-line commands (next) |
| Document tree (AST) with source positions | JSON export, WebAssembly, VS Code extension |
| Errors with codes and line numbers | Images and blockquotes |
| Validator (duplicate ids, blocked links) | |
| HTML output: escaped, unsafe links blocked | |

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
To get a web page from it:

    use docmark_core::{render_html_with, HtmlOptions};
    let page = render_html_with(&document, &HtmlOptions { standalone: true });

Use `render_html(&document)` instead for just the body, to embed in your own page.
How each block becomes HTML, and the security rules, are in [`spec/html.md`](spec/html.md).

## Try it now

Until the real command-line program arrives, an example program renders a file:

    cargo run -p docmark-core --example render -- tests/valid/showcase.dm > page.html

Open `page.html` in a browser. Problems are printed to the terminal.
Add `--fragment` for body-only output.

## Layout

| Path                  | Contents                                   |
|-----------------------|--------------------------------------------|
| `crates/docmark-core` | The engine: lexer, parsers, tree, validator, HTML renderer |
| `crates/docmark-cli`  | The `docmark` program (placeholder)         |
| `tests/suite/`        | All test code                               |
| `tests/valid/`        | `.dm` files that must produce no problems, each with a golden `.html` |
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
After an intended change to the HTML output, refresh the golden files with
`UPDATE_GOLDEN=1 cargo test --test html` and review the diff.

## License

MIT
