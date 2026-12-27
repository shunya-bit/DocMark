# HTML output

`render_html(doc)` returns body content only. `render_html_with(doc, &HtmlOptions { standalone: true })`
returns a complete page. Output is deterministic: the same document always gives the same bytes.

## Element mapping

| DocMark                    | HTML |
|----------------------------|------|
| `# Title {#id}`            | `<h1 id="id">` (levels 1 to 6; `id` only if given) |
| paragraph                  | `<p>` (line breaks inside are kept as newlines) |
| `**x**` / `*x*` / `~~x~~` / `` `x` `` | `<strong>` / `<em>` / `<del>` / `<code>` |
| `---` or `***`             | `<hr>` |
| `[label](url)`             | `<a href="url">label</a>` if the URL is allowed, otherwise just `label` |
| `> quote`                  | `<blockquote>` holding the quote's blocks |
| `![alt](url)`              | `<img src alt loading="lazy" referrerpolicy="no-referrer">` if the URL is allowed, otherwise just the alt text |
| `- a` / `1. a`             | `<ul>` / `<ol>` with `<li>`; an item's own text has no `<p>`, unless the item has several paragraphs, in which case all of them are in `<p>`. Blocks inside an item follow its text. |
| `- [ ] a` / `- [x] a`      | `<li class="dm-task">` with a read-only `<input type="checkbox" disabled>` (plus `checked` when done) before the text |
| `:::code [lang file]`      | `<figure class="dm-code">`, optional `<figcaption>`, `<pre><code class="language-LANG">` |
| `:::math`                  | `<pre class="dm-math">` (plain text; add a maths library in your page if you want typesetting) |
| `:::callout [type title]`  | `<aside class="dm-callout dm-callout--TYPE" role="note">`, optional `<p class="dm-callout__title">` |
| `:::table`                 | `<div class="dm-table-wrap"><table class="dm-table">` with `<thead>` (`<th scope="col">`) and `<tbody>`; centred and right-aligned cells get the class `dm-align-center` or `dm-align-right` |
| `:::columns`               | `<div class="dm-columns" style="--cols: N">` with one `<div class="dm-column">` per column |

## Standalone page

A page has `<!DOCTYPE html>`, `<html lang>`, UTF-8 charset, a viewport tag, the default stylesheet
(`DEFAULT_CSS`, light and dark) and a `<main class="dm-document">` wrapper.

* `<title>` is `@meta` `title` (default `Untitled`).
* `lang` is `@meta` `lang` if it is letters, digits and hyphens (up to 35 characters), otherwise `en`.
* A `Content-Security-Policy` meta tag forbids scripts and remote resources
  except images (`default-src 'none'; img-src *; style-src 'unsafe-inline'`), as a second line of defence.
  `img-src *` allows images from any network address and from files next to the page, but not `data:` images.
* The stylesheet includes print rules (backgrounds off, no page breaks inside code, callouts, tables, quotes
  and images).

## Security rules

1. **All text is escaped**: `&`, `<`, `>`, `"` and `'` in every text node and attribute value, and disallowed C0
   control characters and `DEL` are replaced with U+FFFD (`\t`, `\n`, and `\r` are preserved).
   The renderer never copies raw HTML from a document.
2. **Links and images**: only `http`, `https` and `mailto` URLs, and URLs with no scheme (`#id`, `/path`, `page.html`, `?q`),
   become `<a>`. Control characters and whitespace are ignored when looking for the scheme, because
   browsers ignore them too. Anything else (`javascript:`, `data:`, `vbscript:`, `file:`, ...) is shown as
   plain label text (images: their alt text), and the validator reports warning `DM040`.
   A target starting with two slashes or backslashes (`//host`, `\\host`, `/\host`) is refused as well: it
   names another server, and in a page opened from a Windows file it can make the computer contact a share.
3. **Code language** becomes a class name, so only letters, digits and `-_+#` are kept.
4. **Page language** is used only if it matches the pattern above.
5. `--cols` is a number produced by the renderer, never text from the document. Alignment uses fixed class names.
6. Task checkboxes are written by the renderer with fixed attributes (`type`, `disabled`, `checked`); nothing from the document reaches them.
7. Image `alt` text is escaped like any attribute value, and images are never fetched or inlined by DocMark.
