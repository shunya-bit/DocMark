# Changelog

All notable changes are listed here. DocMark is pre-1.0, so the syntax and the JSON shape may still change.

## Unreleased

### Added
- Blockquotes (`> text`), which can hold any blocks and nest.
- Images (`![alt](url)`), including images inside links; unsafe targets show the alt text.
- Table column alignment from the `|:---:|` separator row (`left`, `center`, `right`).
- List items can continue on indented lines.
- Warning `DM050` for empty columns, tables, callouts and quotes.
- `docs/syntax.md` (full syntax reference), `CONTRIBUTING.md`, `SECURITY.md` and this changelog.
- `#![warn(missing_docs)]` in the core: every public item is documented.

### Changed
- `@meta{` and `@meta   {` are accepted (before, they silently became a paragraph).
- Callouts carry `role="note"`; the default stylesheet has print rules.
- The standalone page's security policy now allows images (`img-src *`) and nothing else new.
- JSON: `table` blocks gain an `alignments` list; there are new `quote` blocks and `image` inlines.
  Older JSON without `alignments` still loads.

### Fixed
- `docmark check` accepts `.DM` and other capitalisations of the extension.
- `docmark check - -` is now a usage error instead of silently reading nothing the second time.
- `tests/Cargo.toml` no longer lists an unused dependency; generated `page.html` is ignored by git.

## 0.1.0 (milestones 1 to 4)

- Lexer, block parser, inline parser, document tree with byte spans, error codes `DM001` to `DM040`.
- Validator: duplicate heading ids, blocked links.
- HTML renderer: everything escaped, unsafe links blocked, standalone page with default stylesheet and
  a Content-Security-Policy.
- `docmark` command: `check`, `html`, `ast`, `explain`.
- Fixture, golden-file, regression and random-input tests; CI on three operating systems plus a WebAssembly check.
