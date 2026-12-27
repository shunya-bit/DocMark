# The `docmark` command

```
docmark check <path>...    Find problems in files or folders (use - for standard input)
docmark html <file>        Render a file as HTML
docmark ast <file>         Print the document tree as JSON
docmark explain [CODE]     Explain an error code
docmark help               Show usage
```

`-` as a file name means standard input. Run `docmark <command> --help` or `docmark help` for the option list.
File names and diagnostic messages printed to the terminal escape control characters (C0, `DEL`, C1) as `\xNN` so
untrusted input cannot emit ANSI escape sequences.

## Commands

### `check`
Reads every file and prints one line per problem, then a summary:

```
notes.dmk:12:1: error[DM010]: Unclosed block
checked 1 file(s): 1 error(s), 0 warning(s)
```

Folders are searched for `.dmk` files (the extension may be in any capitalisation). Hidden folders, `target` and
`node_modules` are skipped, and symbolic links are not followed. Standard input (`-`) can be given only once. A file named directly is checked whatever its extension.
`--deny-warnings` makes warnings (such as `DM040`) fail the run too.

### `html`
Writes a complete page to standard output, or to a file with `-o FILE`. `--fragment` writes only the body
content. Problems are printed to standard error, so they never end up inside the HTML. The page is still
produced when the document has errors, but the exit code reports them. See [html.md](html.md).

### `ast`
Prints the document tree as JSON (indented; `--compact` for one line). This is the same tree the library
returns: root `"version": 1`, optional `"meta"`, and `"blocks"`, where every block and inline node has a `"type"`
and a byte-offset `"span"`. The schema is frozen at version 1 and described in [`docs/ast.md`](../docs/ast.md).
Problems go to standard error.

### `explain`
`docmark explain DM010` prints what a code means and how to fix it. Without a code it lists them all.
The codes are listed in [errors.md](errors.md).

## Exit codes

| Code | Meaning |
|------|---------|
| 0 | Success |
| 1 | Problems found in the documents (errors; warnings too with `--deny-warnings`) |
| 2 | Wrong command line, or something could not be read: a missing file, text that is not UTF-8, a file over 4 GiB (refused before it is loaded), or a folder or file that `check` could not open. `check` reports each one on standard error, still checks everything else, and then exits with 2 so an incomplete check never looks like a pass |

## Examples

```bash
docmark check docs/                      # lint a whole folder
docmark check --deny-warnings docs/      # strict, e.g. in CI
docmark html notes.dmk -o notes.html      # make a page
cat notes.dmk | docmark html - --fragment # filter from standard input
docmark ast notes.dmk --compact | jq .    # inspect the tree
```
