# Changelog

All notable changes are listed here. DocMark's AST JSON schema is frozen at version 1 (`"version": 1`).

## Unreleased

## 0.1.2 (2026-12-31)

### Fixed

- **Parser (`docmark-core`, M4, M5):** Keep nested `@meta` inside quotes as plain paragraph text and stop unclosed late `@meta` blocks at blank or non-`key:` lines.
- **CLI (`docmark-cli`, M8, M9, L1, L10):** Preserve raw `OsString`/`PathBuf` filenames via `docmark_cli::run_os`, escape Unicode bidi override/isolate characters (`U+202A–202E`, `U+2066–2069`) in terminal output, ignore `BrokenPipe` while preserving problem exit codes, and detect same-file hardlinks on Unix.
- **LSP (`docmark-lsp`, M1, M2, M3, M6, L3, L4, L5, L11):** Return `-32700` on malformed JSON bodies without exiting, drain oversized messages without dropping open documents, walk container blocks recursively in `documentSymbol`, refuse colliding IDs and handle escaped link targets in `rename`, pick the smallest matching span in `hover` (so block-wide `DM050` no longer hides inline link hover), add `textEdit` to `:::` completions, and return `-32600` for requests sent after `shutdown`.
- **Habits (`docmark-core`, L7, L8):** Match HTML tag names case-insensitively, avoid flagging prose like `a <b and c> d`, and detect relative-path reference link definitions.
- **Repo & CI (L2, L12):** Update `.gitattributes` to `*.dmk`, read the release version from `Cargo.toml` in `release.yml`, and assert tag consistency with `Cargo.toml`.

## 0.1.1 (2026-12-28)

### Security & Fixes

- **HTML control character filtering (`docmark-core`, H1):** `escape_into` now actually replaces C0 control characters (except `\t`, `\n`, and `\r`) and `DEL` with `U+FFFD`, matching `SECURITY.md` and `spec/html.md`. (This was listed under `0.1.0` by mistake before the code was added.)
- **LSP memory bound (`docmark-lsp`, H2):** Cap published diagnostics per document at `1,000` (plus one summary diagnostic) to prevent out-of-memory kills on files with thousands of errors.
- **Linear-time habit scans (`docmark-core`, H3):** Cache forward stops in `<autolink>`, HTML comment/tag, and link-title `DM060` scanners so hostile inputs run in linear time.
- **CI package check (M7):** Run `cargo package --workspace --locked` so dependent crates are verified against the local `docmark-core`.

### Added

- **Expanded `DM060` Markdown-habit warnings** (merged after the `0.1.0` tag):
  - Line habits: setext H1 underlines (`===`), trailing backslash line breaks, reference-style link definitions, and top-level 4+ space indented blocks.
  - Inline habits: Markdown link/image titles, `<autolinks>`, and raw HTML tags/comments (using an HTML tag allowlist to avoid flagging Rust generics).

### Docs

- Clarify in `README.md` that `DM001`–`DM031` are errors and `DM040`–`DM060` are warnings, and record the `0.1.0` `escape_into` discrepancy below.

## 0.1.0 (2026-12-28)

### Audit fixes included in `0.1.0`

- **O(1) column indexing (`docmark-core`, `docmark-lsp`)**: added 256-byte prefix-sum checkpoints to `LineIndex` and `Utf16Index` to eliminate quadratic slowdowns on single-line files.
- **LSP robustness (`docmark-lsp`)**: evict stale documents on rejected `didOpen`/`didChange`; search from the end of link spans in `find_id_range`; validate rename IDs; fix `:::columns` completion snippet (`+++`); default `Request::method` and drain moderately oversized bodies (up to 64 MiB).
- **CLI & release hardening (`docmark-cli`, `release.yml`, `install.ps1`)**: sanitize terminal output on `Usage`/`Failure` and `check` read errors; report `out.flush()` failures; preserve exit code `1` on broken pipes; refuse same-file overwrite in `docmark html -o`; use portable `tilde='~'` for `.deb`/`.rpm` versions; add a `test` gate before release builds; use `throw` instead of `exit 1` in `install.ps1`.

### Breaking changes to the JSON tree (pre-1.0, before AST v1 freeze)

- **Every inline node now has a `span`**, so a warning can point at the exact link or image instead of the whole
  paragraph. Inline nodes are now objects with named fields (`{"type":"text","text":"a","span":{...}}`) instead of
  `{"type":"text","value":"a"}`.
- **List items are objects**: `{"checked": null|true|false, "children": [...], "span": {...}}` instead of bare lists of blocks.
- New node types: `rule` (block) and `strike` (inline). See `docs/ast.md`.

### Security

- **Terminal output sanitization (`docmark-cli`)**: `report()` now escapes C0 control characters, `DEL`, and C1
  controls as `\xNN` in reported file names and diagnostic messages so untrusted input cannot emit ANSI escape
  sequences.
- **HTML control character filtering (`docmark-core`)**: _(Correction: promised in `0.1.0` docs, actually implemented in `0.1.1`.)_
- **Bounded parser input (`docmark-core`)**: added `MAX_SOURCE_BYTES` (`u32::MAX`), `SourceTooLarge`,
  `check_source_len`, and `try_parse`; `parse()` now returns an empty document with `DM012` instead of panicking on
  oversized input.
- **LSP hardening (`docmark-lsp`)**: bounded header lines (`8 KiB`), total headers (`64 KiB`), message bodies
  (`8 MiB`), open documents (`128`), per-document size (`4 MiB`), and total open document bytes (`32 MiB`). Hover
  text escapes Markdown and wraps user-controlled values in safe code spans.
- Links and images whose target starts with two slashes or backslashes (`//host`, `\\host`, `/\host`) are now
  refused. They name another server, and on a page opened from a Windows file they can contact a network share.

### Added

- **`docmark-lsp` workspace integration**: added the Language Server Protocol server (`crates/docmark-lsp`) to the
  workspace with live diagnostics, document outline, hover cards, go to definition, find references, rename, and
  completions.
- **AST schema version freeze (`SCHEMA_VERSION = 1`)**: added `Document::version` with `#[serde(default)]`
  defaulting to `1` when deserializing older JSON.
- **Release pipeline and installers**: `.github/workflows/release.yml`, `install.sh`, and `install.ps1` build and
  package both `docmark` and `docmark-lsp` for Linux (`musl` `.tar.gz`, `.deb`, `.rpm`, `.pkg.tar.zst`), macOS
  (`x86_64`, `aarch64`), and Windows (`x86_64` `.zip`) with SHA-256 `checksums.txt` and prerelease-safe versioning.
- **Expanded CI**: added Arch Linux and AlmaLinux 9 container test jobs plus a release smoke test and
  `docmark-core` package check.
- **Blocks inside list items**: an item can hold more paragraphs, nested lists, code, math, tables, callouts, columns, quotes,
  headings and rules, written indented under the marker. See the "Blocks inside list items" part of `docs/syntax.md`.
  Items with several paragraphs render all of them in `<p>`.
- Package metadata for crates.io (description, repository, keywords, categories), a README and LICENSE inside each crate,
  and pinned `docmark-core` versions in `docmark-cli` and `docmark-lsp`; `tests/suite/release_tests.rs` keeps them
  in sync.
- `docs/roadmap.md`: the plan, what is done, and the decisions made so far.
- Warning `DM060` for Markdown habits that silently render wrongly: ` ``` ` code fences, `|---|` table rows outside a
  table, YAML front matter, and `_italic_` / `__bold__`. It aims for precision: code is never checked, and identifiers
  such as `snake_case_names` are left alone. `docmark explain DM060` lists them.
- Horizontal rules: `---` or `***` (three or more) on a line of their own.
- `~~strikethrough~~`, rendered as `<del>`.
- Task lists: `- [ ] todo` and `- [x] done`, rendered with a read-only checkbox.
- `DM040` warnings now point at the exact link or image, and `DM050` also covers tables whose only rows are invalid.
- `docs/ast.md`: the JSON tree, node by node.
- The random-input tests now also check that the source under every inline node looks like the node.
- Blockquotes (`> text`), which can hold any blocks and nest.
- Images (`[url]`), including images inside links; unsafe targets show the alt text.
- Table column alignment from the `|:---:|` separator row (`left`, `center`, `right`).
- List items can continue on indented lines.
- Warning `DM050` for empty columns, tables, callouts and quotes.
- `docs/syntax.md` (full syntax reference), `CONTRIBUTING.md`, `SECURITY.md` and this changelog.
- `#![warn(missing_docs)]` in the core: every public item is documented.

### Changed

- **Renamed file extension from `.dm` to `.dmk`** across docs, fixtures, CLI discovery, and specs to avoid GitHub
  Linguist's DreamMaker (BYOND) collision. Existing `.dm-*` HTML CSS classes remain unchanged.
- **Updated roadmap**: removed the separate desktop app plan (DocMark Studio) to focus on `docmark-core`,
  `docmark-cli`, `docmark-lsp`, `docmark-workspace`, and the browser playground.
- **A blank line between two items of the same list no longer splits it into two lists**, and indented text after a blank
  line now stays in the item instead of leaving the list. Indented fences, quotes, headings and rules under an item used to
  show as literal text; they are now real blocks.
- `@meta{` and `@meta   {` are accepted (before, they silently became a paragraph).
- Callouts carry `role="note"`; the default stylesheet has print rules.
- The standalone page's security policy now allows images (`img-src *`) and nothing else new.
- JSON: `table` blocks gain an `alignments` list; there are new `quote` blocks and `image` inlines.
  Older JSON without `alignments` still loads.

### Fixed

- `docmark check` on a folder whose only content is unreadable no longer adds a misleading "no .dmk files found".
- A `+++` line no longer splits paragraphs outside `:::columns`.
- Blocks and quotes nested past the depth limit no longer leak their contents into the blocks around them or lose
  their text: raw blocks are unaffected by the limit, and deeper containers are kept as code with `DM012`.
- Double-backtick code spans (``` ``a`b`` ```) work: a run of backticks closes with a run of the same length.
- `docmark check` refuses files over 4 GiB before loading them, and reports folders or files it cannot read
  (exit code 2) instead of silently skipping them.
- A late `@meta` header is kept when there is no early one, as `docmark explain DM001` always said.
- Attribute pairs must be separated by spaces (tabs were accepted); `@meta` keys follow the attribute key rule.
- The callout background has a fallback for browsers without `color-mix()`.
- `docmark check` accepts `.DMK` and other capitalisations of the extension.
- `docmark check - -` is now a usage error instead of silently reading nothing the second time.
- `tests/Cargo.toml` no longer lists an unused dependency; generated `page.html` is ignored by git.

## 0.1.0 (milestones 1 to 4)

- Lexer, block parser, inline parser, document tree with byte spans, error codes `DM001` to `DM040`.
- Validator: duplicate heading ids, blocked links.
- HTML renderer: everything escaped, unsafe links blocked, standalone page with default stylesheet and
  a Content-Security-Policy.
- `docmark` command: `check`, `html`, `ast`, `explain`.
- Fixture, golden-file, regression and random-input tests; CI on three operating systems plus a WebAssembly check.
