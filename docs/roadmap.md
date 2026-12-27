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
   6. Run `cargo fmt`, `clippy`, the tests and the docs build.
   7. Open a pull request from a short-lived branch to protected `main`, and wait for CI (Ubuntu, macOS, Windows,
      Arch Linux, AlmaLinux 9, lint/docs, release smoke test & package check, WebAssembly) to pass.
   8. Only then, the next step.
3. **Fix known bugs before building on them.**
4. **Safety rules are never relaxed to make a feature easier.**
5. **Decide formats early.** Anything that changes the syntax or the JSON happens before tools depend on it.
6. **The core stays small** (one dependency, `serde`) and contains no user-interface code. Tools are separate crates
   that depend on it.

## Where we are

DocMark is preparing for its first public release (`0.1.0`).

| Area | State |
|------|-------|
| Language | Headings with ids, paragraphs, bold, italic, strikethrough, code spans, links, images, lists (nested, wrapped, tasks, and holding any block), quotes, rules, tables with alignment, callouts, columns, code and math blocks, `@meta` header |
| Engine | Lexer, block parser, inline parser with exact source spans, validator, safe HTML renderer. Always returns a document, even with errors |
| AST schema | Frozen at `SCHEMA_VERSION = 1` (`Document::version`, defaulting to `1` when deserializing older JSON) |
| Diagnostics | 13 stable error codes with exact line and column, `docmark explain`, warnings for Markdown habits (`DM060`) |
| Safety | No raw HTML, everything escaped (C0/`DEL` replaced with U+FFFD), safe link and image targets, CSP on standalone pages, bounded parser/LSP limits, sanitized terminal output, Markdown-escaped LSP hover text |
| Command line | `check` (files, folders, standard input), `html`, `ast` (JSON), `explain`, with CI-friendly exit codes |
| Language server | `docmark-lsp` integrated into the workspace: diagnostics, outline, hover, go to definition, find references, rename, completion |
| Documentation | Syntax reference, frozen v1 JSON tree reference, grammar, error codes, HTML and CLI rules, contributing guide, security policy, changelog, per-crate READMEs |
| Automation | Protected `main` with PR CI on Ubuntu, macOS, Windows, Arch Linux, AlmaLinux 9, lint/docs, release smoke test & package check, and WebAssembly; release workflow builds `docmark` and `docmark-lsp` |
| Packaging | Crate metadata, per-crate README and LICENSE; `docmark-core` packages cleanly; `docmark-cli` and `docmark-lsp` pin `docmark-core` to the workspace version |

## Product scope

DocMark is a single product family centered on the `.dmk` format, its written specification, and its toolchain:

- **`docmark-core`** — the Rust library (lexer, parser, AST v1, validator, HTML renderer, WebAssembly-compatible).
- **`docmark-cli`** — the `docmark` command-line program.
- **`docmark-lsp`** — the Language Server Protocol server for any editor.
- **`docmark-workspace`** *(planned)* — multi-file note indexing, links, backlinks, rename, and file watching.
- **Browser playground** *(planned)* — WebAssembly-powered page with nothing to install.

There is no separate desktop app in this roadmap (the earlier DocMark Studio plan was removed to keep the project
focused on the format, CLI, LSP, and browser playground).

## How things are released

| Piece | What a user gets | Where | When |
|-------|------------------|-------|------|
| `docmark-core` | A library for Rust programmers | crates.io | step 1.7 |
| `docmark-cli` (`docmark`) | One executable file + packages | GitHub Releases, `cargo install`, package managers | steps 1.5 and 1.7 |
| `docmark-lsp` | One executable file + packages | GitHub Releases, `cargo install`, package managers | steps 1.5 and 1.7 |
| Browser playground | A web page, nothing to install | GitHub Pages | Phase 3 |

**Installing without Rust.** `release.yml` builds and packages both `docmark` and `docmark-lsp` for:
- Linux (`x86_64-unknown-linux-musl` `.tar.gz`, plus `.deb`, `.rpm`, and Arch `.pkg.tar.zst`)
- macOS (`x86_64-apple-darwin` and `aarch64-apple-darwin` `.tar.gz`)
- Windows (`x86_64-pc-windows-msvc` `.zip`)

Each release publishes `checksums.txt`, `install.sh`, and `install.ps1`. Users update by re-running the installer
script or using their package manager.

## Phase 1: release `0.1.0`

| Step | What | Status |
|------|------|--------|
| **1.1** | **Package metadata.** Description, repository, keywords, per-crate README and LICENSE, pinned `docmark-core` version, and `tests/suite/release_tests.rs`. | Done |
| **1.2** | **Blocks inside list items**: code, math, tables, callouts and quotes under an item (design note in [`docs/design/list-item-blocks.md`](design/list-item-blocks.md)). | Done |
| **1.3** | **Compatibility freeze.** Added `SCHEMA_VERSION: u32 = 1`, `Document::version` (defaulting to `1`), and tests in `tests/suite/ast.rs` and `tests/suite/cli.rs`. | Done |
| **1.4** | **Real-use pass.** Audited `README.md`, `CONTRIBUTING.md`, and `SECURITY.md`; converted `SECURITY.md` to `.dmk` and verified clean `docmark check --deny-warnings` and `docmark html`. Indented code block `DM060` warning deferred to step 2.1. | Done |
| **1.5** | **Release pipeline & installers.** Patched `.github/workflows/release.yml`, `install.sh`, and `install.ps1` to ship both `docmark` and `docmark-lsp`, handle prerelease versions safely for `.deb`/`.rpm`/`.pkg.tar.zst`, verify SHA-256 checksums, and support dry-run workflow dispatch. | Done |
| **1.6** | **Security hardening & documentation pass.** Completed `SEC-01`–`SEC-12` (bounded LSP framing/storage, Markdown-escaped hover text, sanitized terminal output, C0/`DEL` HTML escaping, bounded `MAX_SOURCE_BYTES` / `try_parse`). Updated all repository docs to reflect `.dmk`, `docmark-lsp`, AST v1, and the current roadmap. | Done |
| **1.7** | **Release.** Run a dry-run (`workflow_dispatch` or `v0.1.0-rc1` tag), date `CHANGELOG.md`, publish `docmark-core` → `docmark-cli` → `docmark-lsp` to crates.io, re-enable `docmark-cli`/`docmark-lsp` `cargo package` checks in `ci.yml`, tag `v0.1.0`, and publish the release notes. | Next |

## Phase 2: `0.2.0` authoring tools

| Step | What |
|------|------|
| 2.1 | Warnings for remaining silent Markdown habits: indented code blocks, link titles, `<autolinks>`, raw HTML tags, reference-style links, backslash line breaks, `===` heading underlines. |
| 2.2 | **Markdown importer** (`docmark import`), with a report of what could not be converted. |
| 2.3 | **Formatter** (`docmark fmt`, `--check`): one canonical layout, idempotent. |
| 2.4 | A data-driven **conformance suite** that locks down the grammar, the HTML and the diagnostics. |
| 2.5 | Richer diagnostics (source snippets, JSON output) and optional `docmark update` self-updater (kept out of `0.1.0` to avoid networking/TLS dependencies in `docmark-cli`). |

## Phase 3: notes, workspace, and playground

| Step | What |
|------|------|
| 3.1 | **nurallink design document**: syntax, how a link finds its note, warning codes, JSON shape. Reviewed before any code. |
| 3.2 | Links in the core: syntax, tree, tests, warnings. |
| 3.3 | **`docmark-workspace`**: reads a folder of notes, builds the note index, resolves links, finds backlinks and broken links, supports rename, watches files. |
| 3.4 | Expand `docmark-lsp` with workspace-aware go to definition, backlinks, rename, and `[[` completions. |
| 3.5 | WebAssembly build and a browser **playground** on GitHub Pages. |

## Phase 4: `1.0`

Freeze the grammar long-term, run sustained fuzzing (`cargo-fuzz`), get an outside security review, write the
compatibility promise, and release `1.0`.

## After `1.0` (backlog)

Footnotes, inline math, automatic heading ids and table of contents, cross-reference checks, includes, syntax
highlighting, themes and templates, a development server, `docmark.toml` and multi-file builds, PDF and EPUB output,
shell completions.

## Decisions made so far

| Decision | Why |
|----------|-----|
| File extension renamed `.dm` → `.dmk` | Avoids GitHub Linguist's DreamMaker (BYOND) collision and confusion with `.md`. Existing `.dm-*` CSS classes in HTML output stay unchanged. |
| AST JSON schema frozen at `version: 1` | Gives `docmark-lsp`, CLI consumers, and future tools a stable contract. |
| `docmark-lsp` lives in the same workspace | Shares `docmark-core` versioning, CI checks, and release packaging. |
| No desktop app in the roadmap | Removes Tauri/installer maintenance so work stays focused on the format, CLI, LSP, and browser playground. |
| Defer `docmark update` to Phase 2 | Keeps `docmark-cli` free of networking/TLS deps and avoids fighting `.deb`/`.rpm`/`.pkg.tar.zst` or `cargo install`. |
| Blocks inside list items belong to `0.1.0` (step 1.2) | The importer and formatter need the final syntax, and list items are already objects. |
