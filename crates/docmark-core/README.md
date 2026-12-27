# docmark-core

The engine behind [DocMark](https://github.com/shunya-bit/DocMark): a document format (`.dmk`) like Markdown, but strict,
safe by default, and with precise errors.

It parses `.dmk` text into a typed tree (frozen at `SCHEMA_VERSION = 1`), validates it, and renders safe HTML. Every
node knows the exact bytes it came from, every problem has a stable code (`DM010`, ...) and a line and column, and a
document is always produced, even when it has errors. The only dependency is `serde`.

```rust
let source = "# Hello\n\nSome **bold** text and a [link](https://example.com).\n";

// Parse and validate in one step: you always get a document back.
let (document, problems) = docmark_core::check(source);

let index = docmark_core::LineIndex::new(source);
for problem in &problems {
    println!("{}", problem.render(&index)); // e.g. 3:1: error[DM010]: Unclosed block
}

// Render a complete page (use `render_html` for just the body).
let page = docmark_core::render_html_with(&document, &docmark_core::HtmlOptions { standalone: true });
```

**Safety.** The renderer never copies raw HTML from a document, escapes all text (replacing disallowed C0 controls and
`DEL` with U+FFFD), refuses unsafe link and image targets such as `javascript:` or `//host/...`, and bounds source
length (`try_parse` returns `SourceTooLarge` above `MAX_SOURCE_BYTES`, while `parse` returns `DM012`).

This is an early preview (`0.1`). See the
[syntax reference](https://github.com/shunya-bit/DocMark/blob/main/docs/syntax.md), the
[frozen AST v1 spec](https://github.com/shunya-bit/DocMark/blob/main/docs/ast.md), and the
[changelog](https://github.com/shunya-bit/DocMark/blob/main/CHANGELOG.md).

Licensed under the MIT license.
