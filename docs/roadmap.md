# DocMark roadmap

This is the plan. It says where the project is, what comes next, in what order, and how each step is judged finished.
It is updated at the end of every step.

## How we work

1. **One step at a time.** A step is small enough to understand in one sitting, and it is finished before the next one
   starts.
2. **The same routine for every step:**
   1. Look at the current code, and confirm what is really there.
   2. Write the tests that describe the goal, including what must **not** happen.
   3. Implement it.
   4. Break it on purpose, to prove the tests notice.
   5. Update the documentation and the changelog.
   6. Run `cargo fmt`, `clippy`, the tests and the docs build on a clean copy.
   7. Push, and wait for all five CI jobs (Linux, macOS, Windows, lint, WebAssembly) to pass.
   8. Only then, the next step.
3. **Fix known bugs before building on them.**
4. **Safety rules are never relaxed to make a feature easier.**
5. **Decide formats early.** Anything that changes the syntax or the JSON happens before tools depend on it.
6. **The core stays small** (one dependency, `serde`) and contains no user-interface code. Tools and apps are separate
   crates that use it.

## Where we are

DocMark is an early preview: not released yet, but working and tested.

| Area | State |
|------|-------|
| Language | Headings with ids, paragraphs, bold, italic, strikethrough, code spans, links, images, lists (nested, wrapped, tasks), quotes, rules, tables with alignment, callouts, columns, code and math blocks, `@meta` header |
| Engine | Lexer, block parser, inline parser with exact source spans, validator, safe HTML renderer. Always returns a document, even with errors |
| Diagnostics | 13 stable error codes with exact line and column, `docmark explain`, warnings for Markdown habits (`DM060`) |
| Safety | No raw HTML, everything escaped, only safe link and image targets, a content security policy on standalone pages, bounded nesting, link length and file size |
| Command line | `check` (files, folders, standard input), `html`, `ast` (JSON), `explain`, with CI-friendly exit codes |
| Tests | About 160 tests: fixtures, expected-output files, regression tests, thousands of random hostile documents, mutation checks |
| Documentation | Syntax reference, JSON tree reference, grammar, error codes, HTML and CLI rules, contributing guide, security policy, changelog |
| Automation | CI on Linux, macOS and Windows, plus a WebAssembly build check |
| Packaging | Crate metadata, per-crate README and LICENSE; the core crate packages and builds (step 1.1) |

## Phase 1: release 0.1.0 (early preview)

A first public release. It promises nothing stable: the syntax and the JSON may still change (see the changelog).

| Step | What | Done when |
|------|------|-----------|
| **1.1** | **Package metadata.** Description, repository, keywords, per-crate README and LICENSE, a version on the CLI's dependency, and a test that keeps all of it true. | `cargo package` builds the core from its packaged copy, and the CLI too once the core is published. *(Done.)* |
| 1.2 | **Blocks inside list items**: code, math, tables, callouts and quotes under an item. Design the indentation rule first. | Examples in the syntax reference render correctly, there are tests both ways, and hostile input is still handled. |
| 1.3 | **A real-use pass.** Write the project's own README and a small docs folder in DocMark, and hand-convert several real Markdown documents. Record every problem. | Every problem found is fixed or consciously deferred in this document. |
| 1.4 | **Release pipeline.** Pushing a version tag builds `docmark` for Linux, macOS and Windows, with SHA-256 checksums, onto a GitHub Release. | A test run produces downloads whose checksums verify. |
| 1.5 | **Repository and user documentation.** Install instructions, GitHub's private vulnerability reporting (the security policy relies on it), issue templates. | A newcomer can install and try DocMark from the README alone. |
| 1.6 | **Release.** Confirm the names (`docmark`, `.dm`), date the changelog, tag `v0.1.0`, publish `docmark-core` and then `docmark-cli`, write the release notes. | `cargo install docmark-cli` works on a machine that has never seen the project. |

## Phase 2: 0.2, authoring tools

| Step | What |
|------|------|
| 2.1 | Warnings for the remaining silent Markdown habits: link titles, `<autolinks>`, raw HTML tags, reference-style links, backslash line breaks, `===` heading underlines. |
| 2.2 | **Markdown importer** (`docmark import`), with a report of what could not be converted. |
| 2.3 | **Formatter** (`docmark fmt`, `--check`): one canonical layout, idempotent. |
| 2.4 | A data-driven **conformance suite** that locks down the grammar, the HTML and the diagnostics. |
| 2.5 | A `version` field in the JSON tree, and a first compatibility policy. |

## Phase 3: 0.3, notes and editors

| Step | What |
|------|------|
| 3.1 | **nurallink design document**: syntax, how a link finds its note, warning codes, JSON shape, which extras are in the first version. Reviewed before any code. |
| 3.2 | Links in the core: syntax, tree, tests, warnings. |
| 3.3 | **`docmark-workspace`**: reads a folder of notes, builds the note index, resolves links, finds backlinks and broken links, supports rename, watches files. |
| 3.4 | **`docmark-lsp`**: live errors, outline, go to definition, hover, completion for `[[`, rename, references. Handles the UTF-16 positions that LSP clients use. |
| 3.5 | WebAssembly build and a browser **playground**. |

## Phase 4: the desktop app

Built with Tauri (Rust plus a web interface) and a CodeMirror editor. It calls the workspace library directly, while
other editors use the language server.

| Step | What |
|------|------|
| 4.1 | Editor and live preview side by side, with errors shown as you type. |
| 4.2 | Open a folder of notes: file tree, search, quick open. |
| 4.3 | Links, backlinks and a graph view. |
| 4.4 | In-place live preview (text turns into formatting as you type). |
| 4.5 | Packaging for Linux, macOS and Windows. |

## Phase 5: 1.0

Freeze the grammar and the JSON, run sustained fuzzing (`cargo-fuzz`), get an outside security review, write the
compatibility promise, and release 1.0.

## After 1.0 (backlog)

Footnotes, inline math, automatic heading ids and table of contents, cross-reference checks, includes, syntax
highlighting, themes and templates, a development server, `docmark.toml` and multi-file builds, PDF and EPUB output,
shell completions, richer diagnostics (source snippets, JSON output).

## Decisions made so far

These were made on your behalf to keep the plan moving. Say so if you want any of them changed.

| Decision | Why |
|----------|-----|
| Blocks inside list items belong to 0.1.0 (step 1.2) | The importer and formatter must know the final syntax, and list items are already objects, so the JSON shape stays the same. |
| Keep the names `docmark` and `.dm` for now, and re-check at step 1.6 | The crate names looked free on crates.io when checked; `.dm` may also be used by another language (BYOND's DreamMaker), so editors could guess wrong. |
| Release 0.1.0 before building the app | Otherwise the syntax keeps shifting under the app. |
| The app uses the workspace library directly; the language server is for other editors | One engine, no work done twice. |
| No VS Code extension for now | The language server serves other editors; VS Code needs a small wrapper that can be added later. |
| nurallink syntax is decided in step 3.1, not before | It affects the grammar and the JSON, so it gets its own reviewed design. |
