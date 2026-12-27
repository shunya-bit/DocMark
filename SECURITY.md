# Security

DocMark is meant to be safe to run on documents you did not write.

## What it guarantees

* **No raw HTML.** Document text is always escaped; there is no way to write a tag that reaches the output.
* **Safe links and images.** Only `http`, `https`, `mailto` and scheme-less targets become links or images. Other
  schemes (`javascript:`, `data:`, `vbscript:`, `file:`, ...) never reach an `href` or `src`, even when disguised with
  capitals, tabs or control characters.
* **No accidental off-site targets.** Targets such as `//host/x` or `\\host\x` are refused, because browsers read
  them as another server (on a page opened from a Windows file, even as a network share).
* **Contained attributes.** Class names, the page language and CSS values come from fixed rules, not from document text.
* **Defence in depth.** Standalone pages include a Content-Security-Policy that forbids scripts and remote resources
  other than images.
* **Bounded work.** Nesting depth, open inline markers and link length are limited, so hostile input cannot overflow
  the stack or cause quadratic slowdowns. The CLI refuses files over 4 GiB before loading them.

The rules are described in [`spec/html.md`](spec/html.md) and tested in `tests/suite/html_tests.rs`, including
thousands of random hostile documents.

## What it does not do

* It does not make *linked* content trustworthy: an allowed `https:` link can still point somewhere bad.
* Images load from the address given, so a document can ask a reader's browser to contact a server. Use the
  fragment output and your own policy if that matters for your site.

## Reporting a problem

Please report suspected vulnerabilities privately (for example through GitHub's "Report a vulnerability" feature on
the repository's Security tab) instead of opening a public issue. Include a small `.dmk` file that shows the problem.
