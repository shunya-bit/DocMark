# DocMark

A document format (`.dm`) and compiler written in Rust.

## Status

Milestone 4 of 6 is done: DocMark can **read, validate and render** `.dm` files, and there is a
`docmark` command-line program.

| Done | Not yet |
|------|---------|
| Lexer, block parser, inline parser | WebAssembly build and browser demo |
| Document tree (AST) with source positions | Language server (editor support) |
| Errors with stable codes and line numbers | Formatter (`docmark fmt`) |
| Validator (duplicate ids, blocked links) | Images, blockquotes, multi-line list items |
| HTML output: escaped, unsafe links blocked | Spans on inline nodes (for exact link errors) |
| CLI: `check`, `html`, `ast`, `explain` | |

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

## The command line

    cargo run -p docmark-cli -- check tests/valid
    cargo run -p docmark-cli -- html tests/valid/showcase.dm -o page.html
    cargo run -p docmark-cli -- ast tests/valid/showcase.dm
    cargo run -p docmark-cli -- explain DM010

Or install it once with `cargo install --path crates/docmark-cli`, then use `docmark check ...`.
Open `page.html` in a browser to see the result. All commands, options and exit codes are in
[`spec/cli.md`](spec/cli.md).

## Using the library

    let source = std::fs::read_to_string("notes.dm")?;
    let (document, problems) = docmark_core::check(&source);

    let index = docmark_core::LineIndex::new(&source);
    for problem in &problems {
        println!("{}", problem.render(&index)); // 3:1: error[DM010]: Unclosed block
    }

    use docmark_core::{render_html_with, HtmlOptions};
    let page = render_html_with(&document, &HtmlOptions { standalone: true });

`check` always returns a usable document, even when there are problems.
Use `render_html(&document)` instead for just the body, to embed in your own page.
How each block becomes HTML, and the security rules, are in [`spec/html.md`](spec/html.md).

## Layout

| Path                  | Contents                                                       |
|-----------------------|----------------------------------------------------------------|
| `crates/docmark-core` | The engine: lexer, parsers, tree, validator, HTML renderer      |
| `crates/docmark-cli`  | The `docmark` program (`src/lib.rs` holds the logic)            |
| `tests/suite/`        | All test code (`tests/lib.rs` has shared helpers)               |
| `tests/valid/`        | `.dm` files that must produce no problems, each with a golden `.html` |
| `tests/invalid/`      | `.dm` files named `DMxxx_*.dm`, which must report that code     |
| `spec/`               | Grammar, error codes, HTML and CLI rules                        |

## Development

Run these before every commit (CI runs the same checks):

    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
    cargo doc --workspace --no-deps --locked

CI uses `--locked`, so `Cargo.lock` must be committed. After adding or changing a dependency,
run `cargo build` once and commit the updated `Cargo.lock`.

Every bug fix needs a test in `tests/suite/regression_tests.rs`.
To cover a new kind of mistake, add a file such as `tests/invalid/DM020_my_case.dm`.
After an intended change to the HTML output, refresh the golden files with
`UPDATE_GOLDEN=1 cargo test --test html` and review the diff.

## License

MIT
