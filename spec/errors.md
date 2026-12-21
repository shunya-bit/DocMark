# DocMark error codes

| Code  | Meaning                                       |
|-------|-----------------------------------------------|
| DM001 | `@meta` is not the first non-blank construct  |
| DM002 | Unknown block type after `:::`                |
| DM003 | Badly written block attributes                |
| DM004 | Badly written line inside `@meta`             |
| DM010 | Unclosed `:::` block (points at the opener)   |
| DM011 | Closing fence with no matching opener         |
| DM012 | Blocks or lists are nested too deeply         |
| DM020 | Duplicate heading `{#id}`                     |
| DM030 | Table row has the wrong number of cells       |
| DM031 | Missing or unknown callout type               |
| DM040 | Link or image uses a blocked URL scheme (warning) |
| DM050 | Empty block: column, table (no lines or no valid rows), callout or quote (warning) |
| DM060 | Looks like Markdown: ``` fence, `|---|` row, YAML front matter, `_italic_` (warning) |
