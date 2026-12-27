# The document tree (JSON)

`docmark ast file.dmk` prints this tree, and the Rust types in `crates/docmark-core/src/ast.rs` are the same thing.
The JSON schema is **frozen at version 1** (`SCHEMA_VERSION = 1`). Backwards-incompatible changes require bumping
`version`.

## Conventions

* Offsets are **bytes** in the UTF-8 source file, counted from 0. A `span` is `{"start": 12, "end": 20}`, and the
  node covers `source[start..end]`. (Line and column are worked out from a span when needed.)
* A byte-order mark at the start of a file is skipped, but offsets still count it.
* Every block and inline node has a `"type"` in `snake_case`.
* Field order in the files is stable, and map keys (such as `@meta`) are sorted.
* When deserializing older JSON without a `version` field, `version` defaults to `1`.

## Document

```json
{
  "version": 1,
  "meta": { "entries": { "title": "Demo", "tags": ["a"] }, "span": { "start": 0, "end": 30 } },
  "blocks": [ ... ]
}
```

`meta` is `null` without a header. Values are strings, finite numbers, booleans or lists of strings.

## Blocks

| `type` | Other fields |
|--------|--------------|
| `heading` | `level` (1-6), `id` (string or null), `inlines`, `span` |
| `paragraph` | `inlines`, `span` |
| `code` | `lang`, `file` (strings or null), `content` (raw text), `span` |
| `math` | `content` (raw text), `span` |
| `callout` | `kind` (`info`, `tip`, `warning`, `danger`), `title`, `children` (blocks), `span` |
| `quote` | `children` (blocks), `span` |
| `table` | `alignments` (`none`, `left`, `center`, `right` per column), `headers` (cells), `rows` (rows of cells), `span`; a cell is a list of inlines |
| `columns` | `columns` (a list of block lists), `span` |
| `list` | `ordered`, `items`, `span` |
| `rule` | `span` |

A list item is `{ "checked": null | true | false, "children": [blocks], "span": {...} }`. `checked` is `null` for an ordinary
item and `true` or `false` for a task item. The first child is the item's own text (a `paragraph`); after it come the item's other blocks (more paragraphs, nested lists, code, quotes, ...).

## Inlines

| `type` | Other fields | `span` covers |
|--------|--------------|---------------|
| `text` | `text` (escapes resolved) | the characters it came from, including any backslashes |
| `bold`, `italic`, `strike` | `children` | from the opening marker to the closing marker |
| `code` | `text` (without the backticks) | including the backticks |
| `link` | `label` (inlines), `url` | from `[` to `)` |
| `image` | `alt` (plain text), `url` | from `![` to `)` |

`url` is exactly what was written. Whether a link or image is *used* is decided later: the HTML renderer shows only
allowed URLs, and the validator warns (`DM040`) about the rest.

## Example

For `Hi **you**` on line 1:

```json
{ "version": 1,
  "meta": null,
  "blocks": [ { "type": "paragraph",
    "inlines": [ { "type": "text", "text": "Hi ", "span": { "start": 0, "end": 3 } },
                 { "type": "bold",
                   "children": [ { "type": "text", "text": "you", "span": { "start": 5, "end": 8 } } ],
                   "span": { "start": 3, "end": 10 } } ],
    "span": { "start": 0, "end": 10 } } ] }
```
