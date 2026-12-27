# Security

DocMark is meant to be safe to run on documents you did not write.

## What it guarantees

* **No raw HTML.** Document text is always escaped; disallowed C0 controls and `DEL` are replaced with U+FFFD
  (preserving `\t`, `\n`, and `\r`). There is no way to write a tag that reaches the output.
* **Safe links and images.** Only `http`, `https`, `mailto` and scheme-less targets become links or images. Other
  schemes (`javascript:`, `data:`, `vbscript:`, `file:`, ...) never reach an `href` or `src`, even when disguised with
  capitals, tabs or control characters.
* **No accidental off-site targets.** Targets such as `//host/x` or `\\host\x` are refused, because browsers read
  them as another server (on a page opened from a Windows file, even as a network share).
* **Contained attributes.** Class names, the page language and CSS values come from fixed rules, not from document text.
* **Defence in depth.** Standalone pages include a Content-Security-Policy that forbids scripts and remote resources
  other than images.
* **Safe terminal output.** `docmark` escapes C0 control characters, `DEL`, and C1 controls as `\xNN` in reported file
  names and diagnostic messages so untrusted input cannot inject ANSI escape sequences.
* **Bounded work.**
  * Core parser: nesting depth, open inline markers, link length, and total source length (`MAX_SOURCE_BYTES`,
    `u32::MAX`) are bounded; `try_parse` returns `SourceTooLarge` and `parse` returns an empty document with `DM012`
    instead of panicking. The CLI refuses files over 4 GiB before loading them.
  * Language server (`docmark-lsp`): header lines (`8 KiB`), total headers (`64 KiB`), message bodies (`8 MiB`),
    open documents (`128`), per-document size (`4 MiB`), and total open document bytes (`32 MiB`) are all bounded.
    User-controlled hover text is Markdown-escaped and wrapped in safe code spans.

The rules are described in [`spec/html.md`](spec/html.md) and [`spec/cli.md`](spec/cli.md), and tested in
`tests/suite/html_tests.rs` (including thousands of random hostile documents), `crates/docmark-cli/src/commands.rs`,
and `crates/docmark-lsp/tests/lsp_tests.rs`.

## What it does not do

* It does not make *linked* content trustworthy: an allowed `https:` link can still point somewhere bad.
* Images load from the address given, so a document can ask a reader's browser to contact a server. Use the
  fragment output and your own policy if that matters for your site.

## Reporting a problem

Please report suspected vulnerabilities privately (for example through GitHub's "Report a vulnerability" feature on
the repository's Security tab) instead of opening a public issue. Include a small `.dmk` file that shows the problem.
