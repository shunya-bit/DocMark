# DocMark

A document format (`.dmk`) and compiler written in Rust.

## Status

DocMark is an **early preview**, not released yet: it can **read, validate and render** `.dmk` files, and there is a
`docmark` command-line program. The plan to the first release, and beyond, is in [`docs/roadmap.md`](docs/roadmap.md).

| Done | Not yet |
|------|---------|
| Lexer, block parser, inline parser (every node has an exact source span) | Real-world trial documents (step 1.3) |
| Document tree (AST), printable as JSON | Markdown importer (`docmark import`) |
| Errors with stable codes and exact line and column, plus warnings for Markdown habits | Formatter (`docmark fmt`) |
| Validator (duplicate ids, blocked links at the exact link, empty blocks) | WebAssembly build and browser demo |
| HTML output: escaped, unsafe links and images blocked | Language server (editor support) |
| CLI: `check`, `html`, `ast`, `explain` | Footnotes, inline math, automatic heading ids |
| Quotes, images, table alignment, blocks inside list items | |
| Horizontal rules, `~~strikethrough~~`, task lists | |

## What a `.dmk` file looks like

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

    ![A description of the picture](picture.png)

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

Block types: `code`, `math`, `callout` (`info`, `tip`, `warning`, `danger`),
`table` and `columns` (separated by `+++`). A longer fence such as `::::`
can wrap a shorter one.

## Documentation

| Read | For |
|------|-----|
| [`docs/syntax.md`](docs/syntax.md) | Every construct, with examples, and a guide for people coming from Markdown |
| [`docs/ast.md`](docs/ast.md) | The JSON document tree, node by node |
| [`docs/roadmap.md`](docs/roadmap.md) | Where the project is, and the plan |
| [`spec/grammar.ebnf`](spec/grammar.ebnf) | The formal grammar |
| [`spec/errors.md`](spec/errors.md) | Every error code (or run `docmark explain DM010`) |
| [`spec/html.md`](spec/html.md) | How blocks become HTML, and the security rules |
| [`spec/cli.md`](spec/cli.md) | Commands, options and exit codes |
| [`SECURITY.md`](SECURITY.md) | What DocMark guarantees, and how to report a problem |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | How the code is organised and what every change needs |
| [`CHANGELOG.md`](CHANGELOG.md) | What changed |

## The command line

    cargo run -p docmark-cli -- check tests/valid
    cargo run -p docmark-cli -- html tests/valid/showcase.dmk -o page.html
    cargo run -p docmark-cli -- ast tests/valid/showcase.dmk
    cargo run -p docmark-cli -- explain DM010

Or install it once with `cargo install --path crates/docmark-cli`, then use `docmark check ...`.
Open `page.html` in a browser to see the result. All commands, options and exit codes are in
[`spec/cli.md`](spec/cli.md).

## Using the library

    let source = std::fs::read_to_string("notes.dmk")?;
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
| `tests/valid/`        | `.dmk` files that must produce no problems, each with a golden `.html` |
| `tests/invalid/`      | `.dmk` files named `DMxxx_*.dmk`, which must report that code     |
| `spec/`, `docs/`      | Grammar, error codes, HTML and CLI rules, syntax reference      |

## Development

Run these before every commit (CI runs the same checks):

    cargo fmt --all --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
    cargo doc --workspace --no-deps --locked

CI uses `--locked`, so `Cargo.lock` must be committed. After adding or changing a dependency,
run `cargo build` once and commit the updated `Cargo.lock`.

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for the full checklist. Every bug fix needs a test in
`tests/suite/regression_tests.rs`.
To cover a new kind of mistake, add a file such as `tests/invalid/DM020_my_case.dmk`.
After an intended change to the HTML output, refresh the golden files with
`UPDATE_GOLDEN=1 cargo test --test html` and review the diff.

## License

MIT
