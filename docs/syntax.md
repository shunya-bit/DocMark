# DocMark syntax reference

A DocMark file (`.dmk`) is plain UTF-8 text. This page describes every construct. The formal rules are in
[`spec/grammar.ebnf`](../spec/grammar.ebnf); if the two ever disagree, that is a bug, so please report it.

**Ground rules**

* DocMark is strict about structure and forgiving about recovery: a mistake produces an error with a code and a
  line number, and the rest of the file is still read. See [Errors](#errors-and-recovery).
* There is no raw HTML. Text such as `<b>` is shown literally, never interpreted.
* Only spaces indent. A tab is ordinary text.
* A leading byte-order mark (BOM) and Windows line endings (CRLF) are accepted.

## Contents

[Metadata](#metadata) · [Headings](#headings) · [Paragraphs](#paragraphs) · [Inline formatting](#inline-formatting) ·
[Lists](#lists) · [Task lists](#task-lists) · [Quotes](#quotes) · [Horizontal rules](#horizontal-rules) · [Code](#code) · [Math](#math) · [Callouts](#callouts) · [Tables](#tables) ·
[Columns](#columns) · [Nesting blocks](#nesting-blocks) · [Errors](#errors-and-recovery) ·
[From Markdown](#coming-from-markdown)

## Metadata

An optional header at the very top of the file (blank lines before it are fine):

```
@meta {
title: "Getting started"
lang: "en"
tags: ["intro", "guide"]
version: 2
draft: false
}
```

* Each line is `key: value`. Values are `"strings"`, numbers, `true`, `false` or lists of strings.
* Inside a string, `\"` is a quote and `\\` is a backslash.
* A key uses letters, digits, `-` and `_` (like block attributes), and may appear only once. Numbers must be finite.
* The header should come first. A late one is reported (`DM001`) but still used if there is no header at the top.
* Spacing before the brace does not matter (`@meta{` works). The word is lowercase only.
* In a standalone HTML page, `title` becomes the page title and `lang` the page language.

## Headings

```
# Level 1
## Level 2 {#custom-id}
###### Level 6
```

* One to six `#`, then a space.
* `{#id}` at the end gives the heading an anchor. Ids use letters, digits, `-` and `_`, and each id may be used
  once per file (error `DM020`). Link to it with `[see](#custom-id)`.

## Paragraphs

Consecutive lines form one paragraph. A blank line starts a new one. Line breaks inside a paragraph are kept in the
tree and shown as ordinary spaces in HTML. There is no hard line break.

## Inline formatting

| Write | Result |
|-------|--------|
| `**bold**` | **bold** |
| `*italic*` | *italic* |
| `~~strikethrough~~` | ~~strikethrough~~ |
| `` `code` `` | `code` (nothing inside is formatted) |
| ``` ``a`b`` ``` | `a`b` (a run of backticks is closed by a run of the same length) |
| `[label](https://example.com)` | a link |
| `![description](picture.png)` | an image |
| `\*` | a literal `*` (any punctuation mark can be escaped with `\`) |

* Formatting nests: `**bold and *italic***`.
* A marker with no partner is plain text, not an error: `2 * 3 * 4` stays as written.
* `*` and `~~` must touch the text they format: `* not italic *` and `~~ not struck ~~` are text. A single `~` is
  just a tilde.
* Link and image targets contain no spaces, may hold balanced `(` `)` pairs, use `\(` and `\)` for others, and are at
  most 2048 bytes. An empty target is not a link.
* Links cannot contain links. An image can sit inside a link: `[![logo](logo.png)](https://example.com)`.
* The image `description` becomes its `alt` text, with formatting removed.
* **Safe targets only.** Links and images are produced only for `http`, `https` and `mailto` addresses and for
  targets with no scheme (`#id`, `/path`, `page.html`, `?q=1`). Anything else, such as `javascript:` or `data:`, is
  shown as plain text (the label, or the image description) and gives warning `DM040`.
* **No other servers by accident.** A target that starts with two slashes (`//host/x`) or backslashes (`\\host`)
  is blocked too: browsers read it as another server, and on a page opened from a Windows file it can make the
  computer contact a network share. Write a full `https://` address instead.

## Lists

```
- A bullet
- Another bullet
  - Nested: indent by 2 or more spaces
  1. Numbered inside bullets
* Stars work too

1. First
2. Second
   continues on an indented line
```

* Items start with `-`, `*` or a number and a dot (`12.`), then a space.
* A line **indented more than the marker** and directly below an item continues that item's text.
* Switching between bullets and numbers at the same level starts a new list.
* A blank line between two items of the same kind keeps them in one list.
* A line that is not indented ends the list (and a blank line followed by one does too).
* Task markers (`- [ ]`) are described under [Task lists](#task-lists).

### Blocks inside list items

Everything **indented more than the marker** belongs to the item. An item can hold more paragraphs, nested lists, code,
math, tables, callouts, columns, quotes, headings and rules:

````
1. Install the tool:

   :::code [lang="bash"]
   cargo install docmark-cli
   :::

2. Check your documents.

   > Warnings do not fail the check unless you ask.

   - a nested bullet
   - another one
````

* The text on the marker line is always plain text: `- > x` and `- # x` show `> x` and `# x`. The blocks come on the
  lines below.
* The indentation of the first line below the marker is removed from all the lines of the body, so any consistent
  indentation works (2 spaces, 3 under `1.`, 4, ...). Indent **everything** that belongs to the item, including the
  inside of a code block: a code line with no indentation ends the item, and the fence is then unclosed (`DM010`).
* Tabs are not indentation, so a tab-indented line does not belong to the item.
* An item with only text renders tight, without `<p>`. An item with **several paragraphs** shows all of them in `<p>`.
* Mistakes stay inside the item: an unclosed fence is reported (`DM010`) at its opening line, and the next item is
  still read normally.
* Items and blocks can nest 32 levels deep. Beyond that you get `DM012` and the text is kept as one paragraph.

## Task lists

```
- [ ] Write the docs
- [x] Fix the bugs
1. [X] Numbered items work too
```

* `[ ]` is an open task, `[x]` or `[X]` a finished one. The marker must be followed by a space or the end of the line,
  so `[]`, `[xx]` and `[x]text` are ordinary text. Escape the bracket (`\[ ]`) to write a literal one.
* In HTML a task item shows a read-only checkbox.

## Quotes

```
> A quote can hold **any** blocks.
>
> - such as a list
> > and another quote
```

* Each line starts with `>` in the first column, optionally followed by one space. A `>` alone is a blank line.
* The text after the markers is read as a small document of its own: headings, lists, code, nested quotes, ...
* The quote ends at the first line without `>`. There is no "lazy" continuation.
* Fences opened inside a quote must be closed inside it.
* To start a paragraph with a literal `>`, escape it: `\> not a quote`.

## Horizontal rules

Three or more `-`, or three or more `*`, alone on a line (starting in the first column) draw a rule:

```
---
```

Lines such as `--`, `- - -` or `--- text` are not rules. Because there are no "setext" headings, a `---` under a line of
text is a rule, not a heading underline.

## Code

````
:::code [lang="rust" file="main.rs"]
fn main() {
    println!("Hello");
}
:::
````

* `lang` adds a class for syntax highlighters. `file` shows a caption. Both are optional.
* Attributes are written `key="value"` and separated by spaces (not tabs).
* The content is raw: nothing inside is interpreted, not even `#` or `**`.
* To show a line that is just `:::` inside, use a longer fence: `::::code` ... `::::`.

## Math

```
:::math
E = mc^2
:::
```

Raw content, like code. It is output as plain text; typesetting is left to the page that shows it.

## Callouts

```
:::callout [type="warning" title="Careful"]
Callouts hold **any** blocks.
:::
```

* `type` is required and must be `info`, `tip`, `warning` or `danger` (error `DM031` otherwise).
* `title` is optional.

## Tables

```
:::table
| Name   | Role     |   Age |
|:-------|:--------:|------:|
| Ada    | Engineer |    36 |
| Grace  | Admiral  |    85 |
:::
```

* The first row is the header. Every row starts and ends with `|` and must have the same number of cells
  (error `DM030`). Use `\|` for a literal pipe. Cells may contain inline formatting.
* The optional separator row directly under the header sets alignment: `:---` left, `:---:` centre, `---:` right,
  `---` none. Without it, all columns are unaligned.

## Columns

```
::::columns
Left column
+++
Right column, with a [link](#top)
::::
```

A line containing only `+++` starts a new column. Any number of columns is allowed. The line only has this meaning
directly inside a `columns` block: everywhere else (in a paragraph, a quote, a callout inside a column, ...) `+++`
is ordinary text.

## Nesting blocks

A block closes with the **same number of colons** it opened with, so a longer fence can wrap shorter ones:

```
::::columns
:::callout [type="tip"]
Callout inside a column
:::
+++
:::code
code in the other column
:::
::::
```

Containers (`callout`, `columns`, quotes) hold blocks. `code`, `math` and `table` hold raw text.

## Errors and recovery

`docmark check` prints `file:line:column: error[CODE]: message`. Run `docmark explain DM010` for details on any code.
The full list is in [`spec/errors.md`](../spec/errors.md).

* **Errors** (like an unclosed block) mean the file is wrong. **Warnings** (blocked links, empty blocks, Markdown
  habits) mean it is probably unfinished or not what you meant.
* The document is always produced, even with errors, so one mistake never hides the rest.
* An unclosed `code`, `math` or `table` block inside a container ends where the container closes, so the damage
  stays local.
* Blocks nested more than 32 levels deep report `DM012`; their text is kept, so nothing is lost or leaks into the
  blocks around them.
* Unknown block types suggest a close match: ``Unknown block type `Code`; did you mean `code`?``

## Coming from Markdown

Markdown never reports mistakes, so Markdown pasted into a `.dmk` file can look fine to `check` and still render wrongly.
DocMark therefore warns (`DM060`) about four habits that are valid DocMark but almost certainly meant as Markdown:

| You wrote | DocMark reads it as | Write this instead |
|-----------|---------------------|--------------------|
| ```` ```rust ```` ... ```` ``` ```` | an inline code span | `:::code [lang="rust"]` ... `:::` |
| `\|---\|---\|` outside a table | plain text | wrap the rows in `:::table` ... `:::` |
| `---`, `title: x`, `---` at the top | a rule, text, a rule | `@meta { title: "x" }` |
| `_italic_` and `__bold__` | plain text with underscores | `*italic*` and `**bold**` |

The warnings aim to be right almost every time: code blocks and code spans are never checked (so a document can still
show Markdown as an example), and `snake_case_names`, file names and URLs are left alone. To keep a literal
`_underscore_` in text, write `\_underscore\_` or put it in a code span. Other differences (link titles, `<autolinks>`,
`[ref]` links, raw HTML, hard line breaks, `&entities;`) are listed in the table below and are not warned about yet.

| Markdown | DocMark |
|----------|---------|
| `# Heading` | the same |
| `**bold**`, `*italic*`, `` `code` `` | the same |
| `[text](url)`, `![alt](url)` | the same (with the safe-target rules above) |
| `- item`, `1. item` | the same; wrapped lines and everything inside an item must be indented |
| `> quote` | the same, but no lazy continuation |
| ```` ``` ```` fenced code | `:::code` ... `:::` |
| pipe tables | `:::table` ... `:::` with the same rows |
| YAML front matter | `@meta { ... }` |
| raw HTML | not supported, by design |
| `---` rule, `~~strike~~`, `- [ ]` tasks | the same |
| footnotes, `[ref]: url` links, autolinks `<url>`, setext headings | not supported yet |
| (none) | callouts, columns, math blocks, explicit heading ids, error codes |
