# docmark-cli

The `docmark` command for [DocMark](https://github.com/shunya-bit/DocMark) (`.dmk`) documents.

```text
docmark check <path>...    find problems in files or folders (use - for standard input)
docmark html <file>        render a file as HTML      (-o FILE, --fragment)
docmark ast <file>         print the document tree as JSON (schema version 1)
docmark explain [CODE]     explain an error code, e.g. docmark explain DM010
```

Exit codes: `0` success, `1` problems found in the documents (warnings too with `--deny-warnings`), `2` wrong command
line or something that could not be read. That makes `docmark check --deny-warnings docs/` suitable for CI.

Reported file names and diagnostic messages escape control characters (C0, `DEL`, C1) as `\xNN` so untrusted input
cannot emit ANSI escape sequences.

Install it with `cargo install docmark-cli` (the program is called `docmark`), or grab a prebuilt binary from
[GitHub Releases](https://github.com/shunya-bit/DocMark/releases).

This is an early preview (`0.1`). Full documentation is in the
[repository](https://github.com/shunya-bit/DocMark).

Licensed under the MIT license.
