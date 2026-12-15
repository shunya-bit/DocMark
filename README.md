# DocMark

A document format (`.dm`) and compiler written in Rust.

**Status:** Milestone 1 of 6. Syntax tree, source positions and diagnostics
are done. There is no parser yet.

## Build and test

    cargo build
    cargo test

## Layout

| Path                  | Contents                     |
|-----------------------|------------------------------|
| `crates/docmark-core` | The engine                   |
| `crates/docmark-cli`  | The `docmark` program        |
| `tests/`              | All tests                    |
| `spec/`               | Grammar and error codes      |

## First upload to GitHub

Create an empty repository on GitHub, then run these in the project folder:

    git init
    git add .
    git commit -m "Milestone 1: AST, spans, diagnostics"
    git branch -M main
    git remote add origin https://github.com/YOUR-NAME/docmark.git
    git push -u origin main

## License

MIT
