use docmark_core::{check, import_markdown};

#[test]
fn converts_common_markdown_to_clean_docmark() {
    let md = "\
---
title: Hello
---

Title
=====

Use _italic_, __bold__, and `keep_snake_case`.

See <https://example.com> and [docs][d].

\x60\x60\x60rust
fn main() {}
\x60\x60\x60

| a | b |
|---|---|
| 1 | 2 |

[d]: https://example.com/docs
";
    let dmk = import_markdown(md);
    assert!(dmk.contains("@meta {"));
    assert!(dmk.contains("title: \"Hello\""));
    assert!(dmk.contains("# Title"));
    assert!(dmk.contains("*italic*"));
    assert!(dmk.contains("**bold**"));
    assert!(dmk.contains("`keep_snake_case`"));
    assert!(dmk.contains("[https://example.com](https://example.com)"));
    assert!(dmk.contains("[docs](https://example.com/docs)"));
    assert!(dmk.contains(":::code [lang=\"rust\"]"));
    assert!(dmk.contains(":::table"));

    let (_doc, problems) = check(&dmk);
    assert!(problems.is_empty(), "unexpected diagnostics: {problems:?}");
}
