# Changelog

All notable changes are listed here. DocMark is pre-1.0, so the syntax and the JSON shape may still change.

## Unreleased

### Breaking changes to the JSON tree (pre-1.0)
- **Every inline node now has a `span`**, so a warning can point at the exact link or image instead of the whole
  paragraph. Inline nodes are now objects with named fields (`{"type":"text","text":"a","span":{...}}`) instead of
  `{"type":"text","value":"a"}`.
- **List items are objects**: `{"checked": null|true|false, "children": [...], "span": {...}}` instead of bare lists of blocks.
- New node types: `rule` (block) and `strike` (inline). See `docs/ast.md`.

### Security
- Links and images whose target starts with two slashes or backslashes (`//host`, `\\host`, `/\host`) are now
  refused. They name another server, and on a page opened from a Windows file they can contact a network share.

### Added
- **Blocks inside list items**: an item can hold more paragraphs, nested lists, code, math, tables, callouts, columns, quotes,
  headings and rules, written indented under the marker. See the "Blocks inside list items" part of `docs/syntax.md`.
  Items with several paragraphs render all of them in `<p>`.
- Package metadata for crates.io (description, repository, keywords, categories), a README and LICENSE inside each crate,
  and a version on the CLI's dependency on the core; `tests/suite/release_tests.rs` keeps them correct.
- `docs/roadmap.md`: the plan, what is done, and the decisions made so far.
- Warning `DM060` for Markdown habits that silently render wrongly: ```` ``` ```` code fences, `|---|` table rows outside a
  table, YAML front matter, and `_italic_` / `__bold__`. It aims for precision: code is never checked, and identifiers
  such as `snake_case_names` are left alone. `docmark explain DM060` lists them.
- Horizontal rules: `---` or `***` (three or more) on a line of their own.
- `~~strikethrough~~`, rendered as `<del>`.
- Task lists: `- [ ] todo` and `- [x] done`, rendered with a read-only checkbox.
- `DM040` warnings now point at the exact link or image, and `DM050` also covers tables whose only rows are invalid.
- `docs/ast.md`: the JSON tree, node by node.
- The random-input tests now also check that the source under every inline node looks like the node.
- Blockquotes (`> text`), which can hold any blocks and nest.
- Images (`![alt](url)`), including images inside links; unsafe targets show the alt text.
- Table column alignment from the `|:---:|` separator row (`left`, `center`, `right`).
- List items can continue on indented lines.
- Warning `DM050` for empty columns, tables, callouts and quotes.
- `docs/syntax.md` (full syntax reference), `CONTRIBUTING.md`, `SECURITY.md` and this changelog.
- `#![warn(missing_docs)]` in the core: every public item is documented.

### Changed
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
