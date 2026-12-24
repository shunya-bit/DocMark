# Design: blocks inside list items (roadmap step 1.2)

**Status: implemented (the four questions below were answered "agree"; the recommendations were adopted as written).**

## The problem

Today a list item can hold text and nested lists, and nothing else. I checked what happens to everything else with the
real program:

| You write (under `- item`) | What you get today |
|----------------------------|--------------------|
| an indented `:::code` block | the words `:::code [lang="rust"]`, the code and `:::` as literal text inside the item, with **no warning** |
| an indented `> quote` | the literal text `> quote` |
| an indented `# heading` or `---` | the literal text |
| a second paragraph after a blank line | it leaves the list and becomes an ordinary paragraph after it |
| text after a nested list | it also leaves the list |
| a blank line between two items | two separate lists |
| a fence on the marker line (`- :::code`) | literal text |

So documents that need a code sample, a quote or a second paragraph inside a list item (very common in guides and
tutorials) silently render wrongly. This is also the last open item in the 0.1.x syntax list, and the importer and the
formatter must know the final rules.

## Goal

An item can hold the same blocks as a callout: more paragraphs, nested lists, code, math, tables, callouts, columns,
quotes, headings and rules. The JSON does not change: `ListItem.children` is already a list of blocks.

## Proposed rules

1. **Which lines belong to an item.** After the marker line, every following line that is indented *more than the marker*
   belongs to it. (For a line that starts a nested list, at least 2 more, exactly as today.) A blank line belongs to the item
   if the next non-blank line also does. The item ends at the first non-blank line that is not indented deeper.
2. **The marker line stays plain text.** `- > x` and `- # x` remain text, as today. Text lines directly below, indented
   deeper, still continue the first paragraph, as today.
3. **The rest of the body is read as blocks.** Its indentation is removed (the indentation of its first line; a less
   indented line loses what it has), and it is parsed like the content of a callout. Fences, quotes, headings, rules,
   lists and paragraphs all work, and items nest recursively. This is the technique already used for quotes, so every
   position stays exact.
4. **Blank lines between sibling items no longer split the list.** `- a`, a blank line, `- b` becomes one list.
   *(Question 2.)*
5. **Rendering.** Items with just text stay tight, as now. An item with more than one paragraph shows all of its
   paragraphs in `<p>` tags, so they look alike.
6. **Limits.** Item bodies count towards the shared nesting limit (32 levels). Beyond it you get `DM012` and the text is
   kept as a paragraph: never lost, never leaking out into the blocks around it.
7. **Errors stay local.** An unclosed fence inside an item gives `DM010` at its opener, and the damage ends where the item
   ends.

## Examples

````text
1. Install the tool:

   :::code [lang="bash"]
   cargo install docmark-cli
   :::

2. Check your documents.

   > Warnings do not fail the check unless you ask.

   - nested bullet
   - another one
````

This is one numbered list with two items. The first holds a paragraph and a code block, the second a paragraph, a quote
and a nested list.

````text
- tight item
- item with two paragraphs

  The second paragraph.
- another tight item
````

The middle item renders both of its paragraphs in `<p>` tags.

## What changes for existing documents

1. Indented fences, quotes, headings and rules under an item become real blocks. Today they show up as literal text, so
   this fixes broken output rather than breaking working output.
2. A blank line followed by an indented line now continues the item, instead of starting a paragraph after the list.
3. A blank line between sibling items keeps one list instead of two *(if Question 2 is yes)*.
4. Indented lines that start with `>`, `#`, `---` or `:::` below an item are no longer continuation text.

Nothing else moves: existing nested lists, wrapped lines and task items must come out exactly as before, and the current
tests for them are the safety net.

## Edge cases

* **Code less indented than its opener.** Lines are cut by the indentation of the body's first line. A code line with *no*
  indentation ends the item, and the fence is then unclosed (`DM010`). The syntax guide will say: indent everything
  under an item.
* **Tabs** are not indentation (unchanged), so a tab-indented line ends the item.
* **Numbered items.** A body line only needs to be indented more than the marker, not as far as the text, so two spaces
  under `1.` works, as today.
* **Columns.** `+++` inside an item body is plain text, as everywhere outside a columns block.
* **Task items** are unchanged.

## Questions for you

My recommendation is in brackets; answer "agree" if you accept all four.

1. Should blocks be allowed on the marker line itself (`- > quote`)? *[No: keep it plain text, which is today's behaviour,
   and revisit later.]*
2. Should a blank line between two sibling items keep one list? *[Yes. It is how Markdown works, and without it a
   multi-paragraph list falls apart. It is a visible change, shown in point 3 above.]*
3. Should an item with several paragraphs show all of them in `<p>`? *[Yes.]*
4. Should headings be allowed inside items? *[Yes, for a uniform rule: an item holds anything a callout can.]*

## Plan for the step

1. Review this note (you).
2. Write the tests first, in both directions: what must now work, and what must not change.
3. Implement it in the parser, reusing the quote technique; replace the special nested-list code with the general rule.
4. Update the renderer for the paragraph rule, the grammar, the syntax guide, the HTML rules and the changelog.
5. Add a showcase example and fixtures, extend the random tests, and measure speed on a large file.
6. Break it on purpose (mutation checks), then the usual clean-copy checks and CI.

## Risks

* It is the largest parser change since quotes, and it replaces today's nested-list code. The existing list tests must
  pass **unchanged**.
* Each nesting level re-reads its lines, at most 32 levels. I will time it on a large file.
