# Contributing to DocMark

Thank you for helping. This page explains how the project is organised and what every change needs.

## The pipeline

```
.dmk text -> lexer -> block parser + inline parser -> tree (AST) -> validator -> outputs (HTML, JSON)
```

Keep the stages separate: the lexer labels lines, the parsers build the tree, the validator checks things that need
the whole tree, and the renderers only read the tree. The CLI and language server are thin layers over the core.

| Path | What lives there |
|------|------------------|
| `crates/docmark-core/src/lexer.rs` | Labels each line (heading, fence, list item, quote, ...) |
| `crates/docmark-core/src/parser.rs` | Blocks: builds the tree, reports mistakes, recovers |
| `crates/docmark-core/src/inline.rs` | Bold, italic, code, links, images, escapes |
| `crates/docmark-core/src/validator.rs` | Whole-document checks |
| `crates/docmark-core/src/html.rs`, `url.rs` | The HTML renderer and the link-safety rule |
| `crates/docmark-core/src/ast.rs` | The tree types (also the frozen v1 JSON shape) |
| `crates/docmark-cli/src/` | The `docmark` command (`lib.rs` holds the logic) |
| `crates/docmark-lsp/src/` | The `docmark-lsp` language server (`protocol.rs`, `server.rs`, `features.rs`, `position.rs`) |
| `tests/suite/` | Workspace tests; `tests/lib.rs` has shared helpers |
| `tests/valid/`, `tests/invalid/` | Fixture files (see below) |
| `spec/`, `docs/` | Grammar, error codes, output rules, syntax reference |

The plan and the order of work are in [`docs/roadmap.md`](docs/roadmap.md); please check it before starting something big.
Bigger changes get a short design note in `docs/design/` first, which is reviewed before any code is written.

## Branches and pull requests

`main` is protected. Always work on a short-lived branch, open a pull request, and wait for CI checks to pass before
merging.

## Before every commit

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
```

CI runs these on Ubuntu, macOS, Windows, Arch Linux, and AlmaLinux 9, plus a release smoke test / package check and a
WebAssembly build check of the core. `--locked` means `Cargo.lock` must be committed; after changing a dependency,
run `cargo build` once and commit the lock file.

## What every change needs

1. **A test.** A bug fix needs a regression test in `tests/suite/regression_tests.rs` that fails without the fix.
   New syntax needs tests in `tests/suite/syntax_tests.rs`.
2. **Documentation.** Update `docs/syntax.md` and `spec/grammar.ebnf` for syntax changes, `spec/html.md` for output
   changes, `spec/cli.md` for command changes, and add a line to `CHANGELOG.md`. Public items in the core need doc
   comments (the compiler enforces this).
3. **Security first.** Anything that writes to HTML must escape text and attribute values, and every URL must pass
   `is_safe_url`. Terminal output must pass `sanitize_terminal`, LSP hover output must escape Markdown, and input sizes
   must stay bounded. Add a case to the hostile-input tests in `tests/suite/html_tests.rs` where relevant.
4. **Tests for private helpers** may sit in a `#[cfg(test)]` module beside the code (for example, CLI size/terminal
   escaping checks and LSP protocol limits); everything else is tested from `tests/` or `crates/docmark-lsp/tests/`.
5. **No panics, no endless loops.** The parser must accept any UTF-8 text. `tests/suite/robustness_tests.rs` feeds it
   thousands of random documents; new syntax should appear in `PIECES` in `tests/lib.rs`.

## Recipes

**Add an error code.** Add a variant to `Code` in `diagnostic.rs`, then fill in `ALL`, `title` and `explanation`
(the compiler will point at the match arms). Add a row to `spec/errors.md` (a test checks both lists agree) and a
fixture `tests/invalid/DMxxx_short_name.dmk`; the fixture test reads the expected code from the file name.

**Add a block type.** Add a `Block` variant in `ast.rs` (with doc comments), parse it in `parser.rs`, handle it in
`validator.rs` and `html.rs`, add the arm to `block_spans` and `collect_inlines` in `tests/lib.rs`, then update the grammar and
syntax reference. The compiler lists every `match` that needs the new arm.

**Add inline syntax.** Extend `inline.rs`. Keep it linear-time: no unbounded re-scanning, and keep the limits
`MAX_OPEN` and `MAX_URL` meaningful. Every node needs an exact `span`: text that is not a plain slice of the file
(wrapped lines, `\|` in tables) is translated back through the `SourceMap`. Add the new marker to
`check_inline_markers` in `tests/lib.rs`, so the random tests verify it. In tests, build expected nodes with the
helpers in `tests/lib.rs` (`text`, `bold`, ...) and compare parsed ones through `strip`, which removes positions.

**Add a Markdown habit warning.** Habits live in `habits.rs`. A warning must be right almost every time, so write the
tests in both directions in `tests/suite/habits_tests.rs`: text that is flagged, and a longer list of look-alikes that
must *not* be. Never inspect raw blocks or code spans, keep the scan linear, and list the habit in the `DM060`
explanation in `diagnostic.rs` and in `docs/syntax.md`.

**Change the HTML output.** Refresh the golden files with `UPDATE_GOLDEN=1 cargo test --test html`, then read the
diff of `tests/valid/*.html` before committing: it is the exact change users will see.

**Add a fixture.** `tests/valid/NAME.dmk` must check clean and needs a matching `NAME.html`.
`tests/invalid/DMxxx_NAME.dmk` must report the code in its name.

## Working style

* Fix known bugs before building on top of them, and keep `main` green.
* Prefer small, well-tested steps. A rough guide for a development stretch is 60% new features, 20% bug fixing and
  20% documentation; during stabilisation, shift more time to fixes and docs.
* Keep dependencies to a minimum: the core must stay small enough for WebAssembly.
