//! Pure LSP feature implementations built directly on `docmark_core`.
//!
//! Each function accepts a parsed [`Document`], optional diagnostics, and a
//! precomputed [`Utf16Index`] so the server loop stays thin and every feature
//! can be unit tested directly.

use crate::position::{Position, Range, Utf16Index};
use docmark_core::{
    is_safe_url, Block, CalloutKind, Diagnostic, Document, Inline, ListItem, Severity, Span,
};
use serde_json::{json, Value};
use std::collections::HashMap;

/// Maximum diagnostics published per document to keep LSP memory bounded.
pub const MAX_PUBLISHED_DIAGNOSTICS: usize = 1_000;

/// Convert DocMark diagnostics into LSP `Diagnostic` JSON objects.
///
/// Severities map directly: `Severity::Error` -> `1` (Error) and
/// `Severity::Warning` -> `2` (Warning). Caps output at
/// [`MAX_PUBLISHED_DIAGNOSTICS`] plus one summary diagnostic if truncated.
pub fn lsp_diagnostics(diagnostics: &[Diagnostic], index: &Utf16Index<'_>) -> Vec<Value> {
    let limit = diagnostics.len().min(MAX_PUBLISHED_DIAGNOSTICS);
    let mut out = Vec::with_capacity(limit + usize::from(diagnostics.len() > limit));
    for d in &diagnostics[..limit] {
        let severity = match d.severity {
            Severity::Error => 1,
            Severity::Warning => 2,
        };
        out.push(json!({
            "range": &index.to_range(d.span),
            "severity": severity,
            "code": d.code.to_string(),
            "message": d.message,
        }));
    }
    if diagnostics.len() > MAX_PUBLISHED_DIAGNOSTICS {
        let omitted = diagnostics.len() - MAX_PUBLISHED_DIAGNOSTICS;
        let last_span = diagnostics[limit - 1].span;
        out.push(json!({
            "range": &index.to_range(last_span),
            "severity": 2,
            "source": "docmark",
            "message": format!("... and {omitted} more diagnostic(s) omitted"),
        }));
    }
    out
}

/// Build a hierarchical LSP `DocumentSymbol` tree from `@meta` and headings.
///
/// Headings nest strictly by level (`H2` under `H1`, `H3` under `H2`, and so
/// on). If a document skips a level (for example, `H3` directly under `H1`),
/// the deeper heading attaches to the nearest enclosing shallower heading.
pub fn document_symbols(doc: &Document, index: &Utf16Index<'_>) -> Vec<Value> {
    let mut root = Vec::new();

    if let Some(meta) = &doc.meta {
        let range = index.to_range(meta.span);
        root.push(json!({
            "name": "@meta",
            "detail": format!("{} entries", meta.entries.len()),
            "kind": 19,
            "range": range,
            "selectionRange": range,
            "children": [],
        }));
    }

    let mut stack: Vec<(u8, Value)> = Vec::new();
    visit_blocks(&doc.blocks, &mut |block| {
        if let Block::Heading {
            level,
            id,
            inlines,
            span,
        } = block
        {
            let title = inlines_to_plain_text(inlines);
            let name = if title.is_empty() {
                format!("Heading {level}")
            } else {
                title
            };
            let range = index.to_range(*span);
            let symbol = json!({
                "name": name,
                "detail": id.as_deref().map(|i| format!("#{i}")).unwrap_or_default(),
                "kind": 15,
                "range": range,
                "selectionRange": range,
                "children": [],
            });

            while let Some((top_level, _)) = stack.last() {
                if *top_level >= *level {
                    let (_, finished) = stack.pop().expect("stack is non-empty");
                    attach_symbol(&mut stack, &mut root, finished);
                } else {
                    break;
                }
            }
            stack.push((*level, symbol));
        }
    });

    while let Some((_, finished)) = stack.pop() {
        attach_symbol(&mut stack, &mut root, finished);
    }

    root
}

/// Return Markdown hover details for the element at `pos`, if any.
///
/// Precedence runs from most specific to broadest:
/// 1. Diagnostic code title and explanation
/// 2. Inline link or image metadata (including URL safety via [`is_safe_url`])
/// 3. Enclosing heading, callout, or code block
pub fn hover(
    source: &str,
    doc: &Document,
    diagnostics: &[Diagnostic],
    index: &Utf16Index<'_>,
    pos: Position,
) -> Option<Value> {
    let offset = index.to_byte_offset(pos) as u32;

    if let Some(diag) = diagnostics.iter().find(|d| contains(d.span, offset)) {
        let md = format!(
            "**{}** - {}\n\n{}",
            diag.code,
            diag.code.title(),
            diag.code.explanation()
        );
        return Some(json!({
            "contents": { "kind": "markdown", "value": md },
            "range": index.to_range(diag.span),
        }));
    }

    let mut found = None;
    visit_inlines(&doc.blocks, &mut |inline| {
        if found.is_some() {
            return;
        }
        match inline {
            Inline::Link { url, span, .. } if contains(*span, offset) => {
                let mut md = format!("**Link**: {}", markdown_code_span(url));
                if !is_safe_url(url) {
                    md.push_str("\n\nWarning: blocked URL scheme (not rendered in HTML).");
                } else if let Some(anchor) = url.strip_prefix('#') {
                    if let Some((_, heading_title, _)) = find_heading(doc, anchor) {
                        md.push_str(&format!(
                            "\n\nJumps to heading: **{}**",
                            escape_markdown(&heading_title)
                        ));
                    } else {
                        md.push_str("\n\nWarning: no heading with this `{#id}` in document.");
                    }
                }
                found = Some(json!({
                    "contents": { "kind": "markdown", "value": md },
                    "range": index.to_range(*span),
                }));
            }
            Inline::Image { alt, url, span } if contains(*span, offset) => {
                let safety = if is_safe_url(url) {
                    "allowed"
                } else {
                    "blocked scheme"
                };
                let md = format!(
                    "**Image**: {} ({safety})\n\nAlt: {}",
                    markdown_code_span(url),
                    escape_markdown(alt)
                );
                found = Some(json!({
                    "contents": { "kind": "markdown", "value": md },
                    "range": index.to_range(*span),
                }));
            }
            _ => {}
        }
    });
    if found.is_some() {
        return found;
    }

    visit_blocks(&doc.blocks, &mut |block| {
        if found.is_some() {
            return;
        }
        match block {
            Block::Heading {
                level,
                id,
                inlines,
                span,
            } if contains(*span, offset) => {
                let title = escape_markdown(&inlines_to_plain_text(inlines));
                let id_line = id
                    .as_deref()
                    .map(|i| format!("\n\nAnchor: {}", markdown_code_span(&format!("#{i}"))))
                    .unwrap_or_default();
                let md = format!("**Heading (H{level})**: {title}{id_line}");
                found = Some(json!({
                    "contents": { "kind": "markdown", "value": md },
                    "range": index.to_range(*span),
                }));
            }
            Block::Callout {
                kind, title, span, ..
            } if contains(*span, offset) => {
                let kind_name = callout_name(*kind);
                let label = escape_markdown(title.as_deref().unwrap_or(kind_name));
                let md = format!("**Callout** ({}): {label}", markdown_code_span(kind_name));
                found = Some(json!({
                    "contents": { "kind": "markdown", "value": md },
                    "range": index.to_range(*span),
                }));
            }
            Block::Code {
                lang, file, span, ..
            } if contains(*span, offset) => {
                let lang_s = lang.as_deref().unwrap_or("plain");
                let file_s = file
                    .as_deref()
                    .map(|f| format!(" ({})", escape_markdown(f)))
                    .unwrap_or_default();
                let md = format!("**Code block** ({}){file_s}", markdown_code_span(lang_s));
                found = Some(json!({
                    "contents": { "kind": "markdown", "value": md },
                    "range": index.to_range(*span),
                }));
            }
            _ => {}
        }
    });

    let _ = source;
    found
}

/// Resolve `[label](#id)` at `pos` to the heading declaring `{#id}`.
pub fn definition(
    uri: &str,
    doc: &Document,
    index: &Utf16Index<'_>,
    pos: Position,
) -> Option<Value> {
    let offset = index.to_byte_offset(pos) as u32;
    let mut target_id: Option<String> = None;

    visit_inlines(&doc.blocks, &mut |inline| {
        if target_id.is_some() {
            return;
        }
        if let Inline::Link { url, span, .. } = inline {
            if contains(*span, offset) {
                if let Some(id) = url.strip_prefix('#') {
                    target_id = Some(id.to_string());
                }
            }
        }
    });

    let id = target_id?;
    let (_, _, heading_span) = find_heading(doc, &id)?;
    Some(json!({
        "uri": uri,
        "range": index.to_range(heading_span),
    }))
}

/// Find all links referencing the heading `{#id}` under `pos`.
///
/// When `include_declaration` is `true`, the heading's own `{#id}` location is
/// included first in the returned list.
pub fn references(
    uri: &str,
    source: &str,
    doc: &Document,
    index: &Utf16Index<'_>,
    pos: Position,
    include_declaration: bool,
) -> Vec<Value> {
    let offset = index.to_byte_offset(pos) as u32;
    let Some(id) = id_at_offset(doc, offset) else {
        return Vec::new();
    };

    let mut locations = Vec::new();
    if include_declaration {
        if let Some((_, _, h_span)) = find_heading(doc, &id) {
            let range = find_id_range(source, h_span, &id, "{#", "}", index)
                .unwrap_or_else(|| index.to_range(h_span));
            locations.push(json!({ "uri": uri, "range": range }));
        }
    }

    visit_inlines(&doc.blocks, &mut |inline| {
        if let Inline::Link { url, span, .. } = inline {
            if url.strip_prefix('#') == Some(id.as_str()) {
                let range = find_link_id_range(source, *span, &id, index)
                    .unwrap_or_else(|| index.to_range(*span));
                locations.push(json!({ "uri": uri, "range": range }));
            }
        }
    });

    locations
}

/// Build a `WorkspaceEdit` renaming the heading `{#id}` under `pos` and every
/// `[label](#id)` reference pointing to it.
///
/// Leading `#` characters and surrounding whitespace in `new_name` are trimmed.
/// Returns `None` if `new_name` is empty, contains invalid characters,
/// collides with an existing heading id, or if no heading id is under `pos`.
pub fn rename(
    uri: &str,
    source: &str,
    doc: &Document,
    index: &Utf16Index<'_>,
    pos: Position,
    new_name: &str,
) -> Option<Value> {
    let clean = new_name.trim().trim_start_matches('#');
    if clean.is_empty()
        || !clean
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }

    let offset = index.to_byte_offset(pos) as u32;
    let old_id = id_at_offset(doc, offset)?;
    if clean != old_id && find_heading(doc, clean).is_some() {
        return None;
    }

    let mut edits = Vec::new();

    if let Some((_, _, h_span)) = find_heading(doc, &old_id) {
        if let Some(range) = find_id_range(source, h_span, &old_id, "{#", "}", index) {
            edits.push(json!({ "range": range, "newText": clean }));
        }
    }

    visit_inlines(&doc.blocks, &mut |inline| {
        if let Inline::Link { url, span, .. } = inline {
            if url.strip_prefix('#') == Some(old_id.as_str()) {
                if let Some(range) = find_link_id_range(source, *span, &old_id, index) {
                    edits.push(json!({ "range": range, "newText": clean }));
                }
            }
        }
    });

    if edits.is_empty() {
        return None;
    }

    let mut changes = HashMap::new();
    changes.insert(uri.to_string(), edits);
    Some(json!({ "changes": changes }))
}

/// Return completion items for `(#id)` anchors, `:::` blocks, and `@meta`.
pub fn completion(
    source: &str,
    doc: &Document,
    index: &Utf16Index<'_>,
    pos: Position,
) -> Vec<Value> {
    let offset = index.to_byte_offset(pos);
    let prefix = &source[..offset.min(source.len())];
    let line_prefix = prefix.rsplit('\n').next().unwrap_or(prefix);

    if let Some(pos_hash) = line_prefix.rfind("(#") {
        let query = &line_prefix[pos_hash + 2..];
        let mut items = Vec::new();
        visit_blocks(&doc.blocks, &mut |block| {
            if let Block::Heading {
                id: Some(id),
                inlines,
                ..
            } = block
            {
                if id.starts_with(query) {
                    items.push(json!({
                        "label": id,
                        "kind": 18,
                        "detail": inlines_to_plain_text(inlines),
                        "insertText": id,
                    }));
                }
            }
        });
        return items;
    }

    let trimmed = line_prefix.trim_start();
    if trimmed.starts_with(':') {
        return [
            ("code", ":::code [lang=\"$1\"]\n$0\n:::", "Raw code block"),
            ("math", ":::math\n$0\n:::", "Raw math block"),
            (
                "callout",
                ":::callout [type=\"${1|info,tip,warning,danger|}\"]\n$0\n:::",
                "Callout box",
            ),
            (
                "table",
                ":::table\n| $1 | $2 |\n|---|---|\n| $0 | |\n:::",
                "Table block",
            ),
            (
                "columns",
                ":::columns\n$1\n+++\n$0\n:::",
                "Multi-column layout",
            ),
        ]
        .into_iter()
        .map(|(name, snippet, detail)| {
            json!({
                "label": format!(":::{name}"),
                "kind": 15,
                "detail": detail,
                "insertText": snippet,
                "insertTextFormat": 2,
            })
        })
        .collect();
    }

    if trimmed.starts_with('@') {
        return vec![json!({
            "label": "@meta",
            "kind": 15,
            "detail": "Document metadata header",
            "insertText": "@meta {\n  title: \"$1\"\n}\n$0",
            "insertTextFormat": 2,
        })];
    }

    Vec::new()
}

fn attach_symbol(stack: &mut [(u8, Value)], root: &mut Vec<Value>, symbol: Value) {
    if let Some((_, parent)) = stack.last_mut() {
        if let Some(children) = parent.get_mut("children").and_then(Value::as_array_mut) {
            children.push(symbol);
            return;
        }
    }
    root.push(symbol);
}

fn contains(span: Span, offset: u32) -> bool {
    offset >= span.start && offset <= span.end
}

fn callout_name(kind: CalloutKind) -> &'static str {
    match kind {
        CalloutKind::Info => "info",
        CalloutKind::Tip => "tip",
        CalloutKind::Warning => "warning",
        CalloutKind::Danger => "danger",
    }
}

fn find_heading(doc: &Document, target_id: &str) -> Option<(u8, String, Span)> {
    let mut found = None;
    visit_blocks(&doc.blocks, &mut |block| {
        if found.is_some() {
            return;
        }
        if let Block::Heading {
            level,
            id: Some(id),
            inlines,
            span,
        } = block
        {
            if id == target_id {
                found = Some((*level, inlines_to_plain_text(inlines), *span));
            }
        }
    });
    found
}

fn id_at_offset(doc: &Document, offset: u32) -> Option<String> {
    let mut found = None;
    visit_inlines(&doc.blocks, &mut |inline| {
        if found.is_some() {
            return;
        }
        if let Inline::Link { url, span, .. } = inline {
            if contains(*span, offset) {
                if let Some(id) = url.strip_prefix('#') {
                    found = Some(id.to_string());
                }
            }
        }
    });
    if found.is_some() {
        return found;
    }

    visit_blocks(&doc.blocks, &mut |block| {
        if found.is_some() {
            return;
        }
        if let Block::Heading {
            id: Some(id), span, ..
        } = block
        {
            if contains(*span, offset) {
                found = Some(id.clone());
            }
        }
    });
    found
}

fn find_id_range(
    source: &str,
    span: Span,
    id: &str,
    prefix: &str,
    suffix: &str,
    index: &Utf16Index<'_>,
) -> Option<Range> {
    let start = span.start as usize;
    let end = (span.end as usize).min(source.len());
    if start >= end || !source.is_char_boundary(start) || !source.is_char_boundary(end) {
        return None;
    }
    let slice = &source[start..end];
    let needle = format!("{prefix}{id}{suffix}");
    let rel = slice.rfind(&needle)?;
    let id_start = start + rel + prefix.len();
    let id_end = id_start + id.len();
    Some(index.to_range(Span::new(id_start as u32, id_end as u32)))
}

fn find_link_id_range(source: &str, span: Span, id: &str, index: &Utf16Index<'_>) -> Option<Range> {
    let start = span.start as usize;
    let end = (span.end as usize).min(source.len());
    if start >= end || !source.is_char_boundary(start) || !source.is_char_boundary(end) {
        return None;
    }
    let slice = &source[start..end];
    let open = slice.rfind("(#")?;
    let rest = &slice[open + 2..];
    let close = rest.find(')')?;
    let raw_target = &rest[..close];

    let mut unescaped = String::with_capacity(raw_target.len());
    let mut chars = raw_target.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                unescaped.push(next);
            }
        } else {
            unescaped.push(c);
        }
    }
    if unescaped != id {
        return None;
    }

    let id_start = start + open + 2;
    let id_end = id_start + close;
    Some(index.to_range(Span::new(id_start as u32, id_end as u32)))
}

fn visit_blocks(blocks: &[Block], f: &mut impl FnMut(&Block)) {
    for block in blocks {
        f(block);
        match block {
            Block::Callout { children, .. } | Block::Quote { children, .. } => {
                visit_blocks(children, f);
            }
            Block::Columns { columns, .. } => {
                for col in columns {
                    visit_blocks(col, f);
                }
            }
            Block::List { items, .. } => {
                for ListItem { children, .. } in items {
                    visit_blocks(children, f);
                }
            }
            Block::Heading { .. }
            | Block::Paragraph { .. }
            | Block::Code { .. }
            | Block::Math { .. }
            | Block::Table { .. }
            | Block::Rule { .. } => {}
        }
    }
}

fn visit_inlines(blocks: &[Block], f: &mut impl FnMut(&Inline)) {
    visit_blocks(blocks, &mut |block| match block {
        Block::Heading { inlines, .. } | Block::Paragraph { inlines, .. } => {
            walk_inline_slice(inlines, f);
        }
        Block::Table { headers, rows, .. } => {
            for cell in headers {
                walk_inline_slice(cell, f);
            }
            for row in rows {
                for cell in row {
                    walk_inline_slice(cell, f);
                }
            }
        }
        _ => {}
    });
}

fn walk_inline_slice(inlines: &[Inline], f: &mut impl FnMut(&Inline)) {
    for inline in inlines {
        f(inline);
        match inline {
            Inline::Bold { children, .. }
            | Inline::Italic { children, .. }
            | Inline::Strike { children, .. } => walk_inline_slice(children, f),
            Inline::Link { label, .. } => walk_inline_slice(label, f),
            Inline::Text { .. } | Inline::Code { .. } | Inline::Image { .. } => {}
        }
    }
}

fn inlines_to_plain_text(inlines: &[Inline]) -> String {
    let mut out = String::new();
    for inline in inlines {
        match inline {
            Inline::Text { text, .. } | Inline::Code { text, .. } => out.push_str(text),
            Inline::Bold { children, .. }
            | Inline::Italic { children, .. }
            | Inline::Strike { children, .. } => out.push_str(&inlines_to_plain_text(children)),
            Inline::Link { label, .. } => out.push_str(&inlines_to_plain_text(label)),
            Inline::Image { alt, .. } => out.push_str(alt),
        }
    }
    out
}

fn escape_markdown(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        if c.is_control() {
            out.push(' ');
            continue;
        }
        if matches!(
            c,
            '\\' | '`'
                | '*'
                | '_'
                | '{'
                | '}'
                | '['
                | ']'
                | '<'
                | '>'
                | '('
                | ')'
                | '#'
                | '+'
                | '-'
                | '.'
                | '!'
                | '|'
                | '~'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn markdown_code_span(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let mut max_run = 0usize;
    let mut cur_run = 0usize;
    for c in cleaned.chars() {
        if c == '`' {
            cur_run += 1;
            max_run = max_run.max(cur_run);
        } else {
            cur_run = 0;
        }
    }
    let fence = "`".repeat(max_run + 1);
    let needs_pad = cleaned.starts_with('`')
        || cleaned.ends_with('`')
        || cleaned.starts_with(' ')
        || cleaned.ends_with(' ');
    if needs_pad {
        format!("{fence} {cleaned} {fence}")
    } else {
        format!("{fence}{cleaned}{fence}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use docmark_core::check;

    const SAMPLE: &str = "\
@meta {
  title: \"Guide\"
}

# Intro {#intro}

See [details](#details) and [missing](#nowhere).

## Details {#details}

Jump back to [intro](#intro).

:::callout [type=\"tip\" title=\"Note\"]
Helpful text.
:::
";

    #[test]
    fn builds_nested_document_symbols() {
        let (doc, _) = check(SAMPLE);
        let idx = Utf16Index::new(SAMPLE);
        let symbols = document_symbols(&doc, &idx);

        assert_eq!(symbols.len(), 2);
        assert_eq!(symbols[0]["name"], "@meta");
        assert_eq!(symbols[1]["name"], "Intro");
        assert_eq!(symbols[1]["detail"], "#intro");
        assert_eq!(symbols[1]["children"][0]["name"], "Details");
        assert_eq!(symbols[1]["children"][0]["detail"], "#details");
    }

    #[test]
    fn document_symbols_includes_nested_container_headings() {
        let src = ":::callout [type=\"info\"]\n## Inside {#inside}\n:::\n";
        let (doc, _) = check(src);
        let idx = Utf16Index::new(src);
        let symbols = document_symbols(&doc, &idx);

        assert_eq!(symbols.len(), 1);
        assert_eq!(symbols[0]["name"], "Inside");
        assert_eq!(symbols[0]["detail"], "#inside");
    }

    #[test]
    fn resolves_definition_and_references() {
        let (doc, _) = check(SAMPLE);
        let idx = Utf16Index::new(SAMPLE);
        let uri = "file:///sample.dmk";
        // Cursor inside `[details](#details)` on line 6.
        let pos = Position {
            line: 6,
            character: 6,
        };

        let def = definition(uri, &doc, &idx, pos).expect("expected definition");
        assert_eq!(def["uri"], uri);
        assert_eq!(def["range"]["start"]["line"], 8);

        let refs_with_decl = references(uri, SAMPLE, &doc, &idx, pos, true);
        assert_eq!(refs_with_decl.len(), 2);

        let refs_only = references(uri, SAMPLE, &doc, &idx, pos, false);
        assert_eq!(refs_only.len(), 1);
    }

    #[test]
    fn renames_declaration_and_links() {
        let (doc, _) = check(SAMPLE);
        let idx = Utf16Index::new(SAMPLE);
        let uri = "file:///sample.dmk";
        let pos = Position {
            line: 8,
            character: 5,
        };

        let edit = rename(uri, SAMPLE, &doc, &idx, pos, "#more-info").expect("expected edit");
        let edits = edit["changes"][uri].as_array().expect("expected array");
        assert_eq!(edits.len(), 2);
        for item in edits {
            assert_eq!(item["newText"], "more-info");
        }

        // Invalid names return None.
        assert!(rename(uri, SAMPLE, &doc, &idx, pos, "   ").is_none());
        assert!(rename(uri, SAMPLE, &doc, &idx, pos, "bad name").is_none());
    }

    #[test]
    fn hovers_on_links_and_diagnostics() {
        let src = "[bad](javascript:alert(1))";
        let (doc, diags) = check(src);
        let idx = Utf16Index::new(src);
        let info = hover(
            src,
            &doc,
            &diags,
            &idx,
            Position {
                line: 0,
                character: 2,
            },
        )
        .expect("expected hover");
        let value = info["contents"]["value"].as_str().expect("markdown text");
        assert!(value.contains("DM040"));
    }

    #[test]
    fn completes_anchors_blocks_and_meta() {
        let (doc, _) = check(SAMPLE);
        let idx = Utf16Index::new(SAMPLE);

        let anchor_src = "See [x](#de";
        let anchor_idx = Utf16Index::new(anchor_src);
        let anchor_items = completion(
            anchor_src,
            &doc,
            &anchor_idx,
            Position {
                line: 0,
                character: anchor_src.len() as u32,
            },
        );
        assert_eq!(anchor_items.len(), 1);
        assert_eq!(anchor_items[0]["label"], "details");

        let block_src = ":::";
        let block_idx = Utf16Index::new(block_src);
        let block_items = completion(
            block_src,
            &doc,
            &block_idx,
            Position {
                line: 0,
                character: 3,
            },
        );
        assert!(block_items.iter().any(|i| i["label"] == ":::callout"));

        let meta_src = "@";
        let meta_idx = Utf16Index::new(meta_src);
        let meta_items = completion(
            meta_src,
            &doc,
            &meta_idx,
            Position {
                line: 0,
                character: 1,
            },
        );
        assert_eq!(meta_items[0]["label"], "@meta");
        let _ = idx;
    }

    #[test]
    fn rename_rejects_invalid_ids_and_targets_url_not_label() {
        let src = "# Old {#old}\n\n[see (#old) here](#old)\n";
        let (doc, _) = check(src);
        let idx = Utf16Index::new(src);
        let uri = "file:///dup.dmk";
        let pos = Position {
            line: 0,
            character: 2,
        };

        assert!(rename(uri, src, &doc, &idx, pos, "a}b)").is_none());
        assert!(rename(uri, src, &doc, &idx, pos, "bad/id").is_none());

        let edit = rename(uri, src, &doc, &idx, pos, "new-id").expect("expected edit");
        let edits = edit["changes"][uri].as_array().expect("expected array");
        assert_eq!(edits.len(), 2);
        // The link edit must point at `(#old)` at the end, not inside `[see (#old) here]`.
        let link_start = edits[1]["range"]["start"]["character"].as_u64().unwrap();
        assert_eq!(
            link_start,
            src.lines().nth(2).unwrap().rfind("#old").unwrap() as u64 + 1
        );
    }

    #[test]
    fn rename_refuses_collision_and_handles_escaped_target() {
        let src = "# One {#one}\n\n## Two {#a-b}\n\nSee [two](#a\\-b).\n";
        let (doc, _) = check(src);
        let idx = Utf16Index::new(src);
        let uri = "file:///escape.dmk";
        let pos = Position {
            line: 2,
            character: 4,
        };

        assert!(rename(uri, src, &doc, &idx, pos, "one").is_none());

        let edit = rename(uri, src, &doc, &idx, pos, "renamed").expect("rename edit");
        let edits = edit["changes"][uri].as_array().expect("edits array");
        assert_eq!(edits.len(), 2);
    }

    #[test]
    fn columns_completion_uses_plus_separator() {
        let (doc, _) = check("");
        let src = ":::";
        let idx = Utf16Index::new(src);
        let items = completion(
            src,
            &doc,
            &idx,
            Position {
                line: 0,
                character: 3,
            },
        );
        let cols = items.iter().find(|i| i["label"] == ":::columns").unwrap();
        let text = cols["insertText"].as_str().unwrap();
        assert!(text.contains("\n+++\n"));
        assert!(!text.contains("\n---\n"));
    }

    #[test]
    fn caps_published_diagnostics() {
        let src = ":::\n".repeat(1_200);
        let (_, diags) = docmark_core::check(&src);
        assert!(diags.len() > MAX_PUBLISHED_DIAGNOSTICS);
        let idx = Utf16Index::new(&src);
        let out = lsp_diagnostics(&diags, &idx);
        assert_eq!(out.len(), MAX_PUBLISHED_DIAGNOSTICS + 1);
        let last = out.last().unwrap()["message"].as_str().unwrap();
        assert!(last.contains("more diagnostic(s) omitted"), "{last}");
    }
}
