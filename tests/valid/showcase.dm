@meta {
title: "DocMark showcase"
lang: "en"
tags: ["demo", "all-features"]
}

# DocMark showcase {#top}

DocMark turns plain text into a clean web page. You can write **bold**,
*italic*, `inline code` and [links](https://example.com), or jump to the
[table of features](#features).

## Features {#features}

- Headings, paragraphs and lists
  - Lists can nest
  - and mix bullets with numbers:
    1. first
    2. second
- Callouts, tables, columns, code and maths

:::callout [type="tip" title="Tip"]
Callouts hold **any** blocks, even lists:

- like this one
:::

:::callout [type="warning"]
Careful: unclosed blocks are reported with the line they started on.
:::

### A table

:::table
| Block | Contents |
| `code` | Raw text |
| `callout` | Other blocks |
| `columns` | Side-by-side blocks |
:::

### Columns

::::columns
Left side, with a [safe relative link](docs/page.html).
+++
:::callout [type="danger" title="Right side"]
Columns can hold callouts too.
:::
::::

### Code and maths

:::code [lang="rust" file="main.rs"]
fn main() {
    println!("Hello <world> & friends");
}
:::

:::math
E = mc^2
:::

Escaped markers stay plain: \*not italic\* and 5 * 3 * 2.
