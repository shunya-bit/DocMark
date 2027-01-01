//! Convert common Markdown syntax into clean DocMark (`.dmk`).
//!
//! Designed as a practical, zero-dependency importer targeting the constructs
//! reported by `DM060` while leaving valid DocMark blocks and inline code
//! spans untouched.

use std::collections::{HashMap, HashSet};

/// Convert a Markdown string into DocMark (`.dmk`) syntax.
///
/// The output uses Unix (`\n`) line endings and ends with a single newline if
/// the input is non-empty.
pub fn import_markdown(input: &str) -> String {
    let normalized = input
        .strip_prefix('\u{feff}')
        .unwrap_or(input)
        .replace("\r\n", "\n")
        .replace('\r', "\n");

    let all_lines: Vec<&str> = normalized.split('\n').collect();
    let mut i = 0usize;
    let mut out: Vec<String> = Vec::new();

    // 1. Optional YAML front matter at the very top of the document.
    if let Some((meta_lines, next_i)) = extract_front_matter(&all_lines) {
        out.extend(meta_lines);
        i = next_i;
        if i < all_lines.len() && !all_lines[i].trim().is_empty() {
            out.push(String::new());
        }
    }

    // 2. Collect reference-style link definitions outside code fences.
    let (body_lines, refs) = collect_ref_links(&all_lines[i..]);

    // 3. Walk blocks line by line.
    let mut idx = 0usize;
    let mut prev_blank = true;
    while idx < body_lines.len() {
        let line = body_lines[idx];
        let trimmed = line.trim();

        // Fenced code blocks: ```lang or ~~~lang
        if let Some((marker, run, lang)) = parse_code_fence_open(trimmed) {
            if lang.is_empty() {
                out.push(":::code".to_string());
            } else {
                let escaped = escape_attr_value(lang);
                out.push(format!(":::code [lang=\"{escaped}\"]"));
            }
            idx += 1;
            while idx < body_lines.len() {
                let inner = body_lines[idx];
                if is_code_fence_close(inner.trim(), marker, run) {
                    idx += 1;
                    break;
                }
                out.push(inner.to_string());
                idx += 1;
            }
            out.push(":::".to_string());
            prev_blank = false;
            continue;
        }

        // Preserve existing DocMark raw blocks (`:::code`, `:::math`, `:::table`).
        if let Some(kind) = docmark_raw_block_open(trimmed) {
            let close_fence = ":::";
            let _ = kind;
            out.push(line.to_string());
            idx += 1;
            while idx < body_lines.len() {
                let inner = body_lines[idx];
                out.push(inner.to_string());
                idx += 1;
                if inner.trim() == close_fence {
                    break;
                }
            }
            prev_blank = false;
            continue;
        }

        // Markdown tables (header + separator row + optional body rows).
        if idx + 1 < body_lines.len()
            && line.contains('|')
            && is_table_separator(body_lines[idx + 1].trim())
        {
            out.push(":::table".to_string());
            out.push(convert_inlines(line, &refs));
            out.push(body_lines[idx + 1].to_string());
            idx += 2;
            while idx < body_lines.len() {
                let row = body_lines[idx];
                if row.trim().is_empty() || !row.contains('|') {
                    break;
                }
                out.push(convert_inlines(row, &refs));
                idx += 1;
            }
            out.push(":::".to_string());
            prev_blank = false;
            continue;
        }

        // Setext heading underlines (`===` -> H1, `---` -> H2).
        if idx + 1 < body_lines.len() && !trimmed.is_empty() && !trimmed.starts_with('#') {
            let next_trimmed = body_lines[idx + 1].trim();
            if is_setext_underline(next_trimmed, '=') {
                out.push(format!("# {}", convert_inlines(trimmed, &refs)));
                idx += 2;
                prev_blank = false;
                continue;
            }
            if is_setext_underline(next_trimmed, '-') {
                out.push(format!("## {}", convert_inlines(trimmed, &refs)));
                idx += 2;
                prev_blank = false;
                continue;
            }
        }

        // Top-level 4+ space indented code block following a blank line.
        if prev_blank && line.starts_with("    ") && !trimmed.is_empty() {
            out.push(":::code".to_string());
            while idx < body_lines.len() {
                let cur = body_lines[idx];
                if cur.trim().is_empty() {
                    if idx + 1 < body_lines.len() && body_lines[idx + 1].starts_with("    ") {
                        out.push(String::new());
                        idx += 1;
                        continue;
                    }
                    break;
                }
                if let Some(stripped) = cur.strip_prefix("    ") {
                    out.push(stripped.to_string());
                    idx += 1;
                } else {
                    break;
                }
            }
            out.push(":::".to_string());
            prev_blank = false;
            continue;
        }

        if trimmed.is_empty() {
            out.push(String::new());
            prev_blank = true;
            idx += 1;
            continue;
        }

        // Strip trailing Markdown backslash hard line break.
        let cleaned = strip_trailing_backslash(line);
        out.push(convert_inlines(cleaned, &refs));
        prev_blank = false;
        idx += 1;
    }

    // Trim trailing blank lines, then ensure a single final newline if non-empty.
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    if out.is_empty() {
        String::new()
    } else {
        let mut result = out.join("\n");
        result.push('\n');
        result
    }
}

fn extract_front_matter(lines: &[&str]) -> Option<(Vec<String>, usize)> {
    if lines.first().map(|l| l.trim()) != Some("---") {
        return None;
    }
    let close_rel = lines[1..].iter().position(|l| l.trim() == "---")?;
    let yaml_lines = &lines[1..=close_rel];
    let mut entries: Vec<(String, String)> = Vec::new();
    for raw in yaml_lines {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (key, val) = trimmed.split_once(':')?;
        let key = key.trim();
        if key.is_empty()
            || !key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return None;
        }
        let val = val.trim();
        let unquoted = val
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .or_else(|| val.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
            .unwrap_or(val);
        entries.push((key.to_string(), unquoted.to_string()));
    }
    if entries.is_empty() {
        return None;
    }
    let mut block = vec!["@meta {".to_string()];
    for (k, v) in entries {
        block.push(format!("  {k}: \"{}\"", escape_attr_value(&v)));
    }
    block.push("}".to_string());
    Some((block, close_rel + 2))
}

fn collect_ref_links<'a>(lines: &'a [&'a str]) -> (Vec<&'a str>, HashMap<String, String>) {
    let mut kept = Vec::with_capacity(lines.len());
    let mut refs = HashMap::new();
    let mut in_fence: Option<(char, usize)> = None;

    for &line in lines {
        let trimmed = line.trim();
        if let Some((marker, run)) = in_fence {
            kept.push(line);
            if is_code_fence_close(trimmed, marker, run) {
                in_fence = None;
            }
            continue;
        }
        if let Some((marker, run, _)) = parse_code_fence_open(trimmed) {
            in_fence = Some((marker, run));
            kept.push(line);
            continue;
        }
        if let Some((label, url)) = parse_ref_link_def(trimmed) {
            refs.insert(label.to_ascii_lowercase(), url.to_string());
            continue;
        }
        kept.push(line);
    }

    (kept, refs)
}

fn parse_ref_link_def(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix('[')?;
    let (label, after) = rest.split_once("]:")?;
    let label = label.trim();
    if label.is_empty() || label.contains('[') || label.contains(']') {
        return None;
    }
    let target = after.split_whitespace().next()?;
    let looks_like_url = target.starts_with("http://")
        || target.starts_with("https://")
        || target.starts_with("mailto:")
        || target.starts_with('/')
        || target.starts_with('#')
        || target.contains('/');
    looks_like_url.then_some((label, target))
}

fn parse_code_fence_open(trimmed: &str) -> Option<(char, usize, &str)> {
    for marker in ['`', '~'] {
        let run = trimmed.chars().take_while(|&c| c == marker).count();
        if run >= 3 {
            let info = trimmed[run..].trim();
            if info
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '+' | '#' | '.' | '-' | ' '))
            {
                let lang = info.split_whitespace().next().unwrap_or("");
                return Some((marker, run, lang));
            }
        }
    }
    None
}

fn is_code_fence_close(trimmed: &str, marker: char, min_run: usize) -> bool {
    let run = trimmed.chars().take_while(|&c| c == marker).count();
    run >= min_run && trimmed[run..].trim().is_empty()
}

fn docmark_raw_block_open(trimmed: &str) -> Option<&'static str> {
    let rest = trimmed.strip_prefix(":::")?;
    let kind = rest.split_whitespace().next()?;
    match kind {
        "code" => Some("code"),
        "math" => Some("math"),
        "table" => Some("table"),
        _ => None,
    }
}

fn is_table_separator(line: &str) -> bool {
    if !line.contains('|') || !line.contains('-') {
        return false;
    }
    let mut any = false;
    let ok = line
        .split('|')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .all(|cell| {
            any = true;
            let cell = cell.strip_prefix(':').unwrap_or(cell);
            let cell = cell.strip_suffix(':').unwrap_or(cell);
            !cell.is_empty() && cell.chars().all(|c| c == '-')
        });
    any && ok
}

fn is_setext_underline(trimmed: &str, ch: char) -> bool {
    trimmed.len() >= 3 && trimmed.chars().all(|c| c == ch)
}

fn strip_trailing_backslash(line: &str) -> &str {
    if !line.ends_with('\\') {
        return line;
    }
    let backslashes = line.bytes().rev().take_while(|&b| b == b'\\').count();
    if backslashes % 2 == 1 {
        &line[..line.len() - 1]
    } else {
        line
    }
}

fn escape_attr_value(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn find_cached(
    line: &str,
    needle: u8,
    from: usize,
    cache: &mut Option<Option<usize>>,
) -> Option<usize> {
    match *cache {
        Some(None) => return None,
        Some(Some(pos)) if pos >= from => return Some(pos),
        _ => {}
    }
    let found = line
        .as_bytes()
        .get(from..)
        .and_then(|slice| slice.iter().position(|&b| b == needle))
        .map(|rel| from + rel);
    *cache = Some(found);
    found
}

/// Convert inline Markdown habits while leaving inline code spans untouched.
fn convert_inlines(line: &str, refs: &HashMap<String, String>) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0usize;

    // Negative/forward caches so unclosed delimiters never rescan the line O(n^2).
    let mut next_gt: Option<Option<usize>> = None;
    let mut next_rb: Option<Option<usize>> = None;
    let mut next_rp: Option<Option<usize>> = None;
    let mut no_close_us1 = false;
    let mut no_close_us2 = false;
    let mut failed_bt_runs: Option<HashSet<usize>> = None;

    while i < bytes.len() {
        // Leave inline code spans untouched.
        if bytes[i] == b'`' {
            let run = bytes[i..].iter().take_while(|&&b| b == b'`').count();
            let fence = &line[i..i + run];
            let already_failed = failed_bt_runs.as_ref().is_some_and(|s| s.contains(&run));
            if !already_failed {
                if let Some(close_rel) = find_matching_backticks(&line[i + run..], run) {
                    let end = i + run + close_rel + run;
                    out.push_str(&line[i..end]);
                    i = end;
                    continue;
                }
                failed_bt_runs.get_or_insert_with(HashSet::new).insert(run);
            }
            out.push_str(fence);
            i += run;
            continue;
        }

        // Preserve backslash escapes verbatim.
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            let ch = line[i + 1..].chars().next().unwrap_or('\\');
            let len = 1 + ch.len_utf8();
            out.push_str(&line[i..i + len]);
            i += len;
            continue;
        }

        // Autolinks: <https://...>, <http://...>, <user@domain.tld>
        if bytes[i] == b'<' {
            if let Some(gt) = find_cached(line, b'>', i + 1, &mut next_gt) {
                let inner = &line[i + 1..gt];
                if let Some(link) = convert_autolink(inner) {
                    out.push_str(&link);
                    i = gt + 1;
                    continue;
                }
            }
        }

        // Links/images with optional title or reference-style targets.
        if bytes[i] == b'[' || (bytes[i] == b'!' && bytes.get(i + 1) == Some(&b'[')) {
            let is_image = bytes[i] == b'!';
            let bracket = if is_image { i + 1 } else { i };
            if let Some(close_b) = find_cached(line, b']', bracket + 1, &mut next_rb) {
                let label = &line[bracket + 1..close_b];
                let after = close_b + 1;

                // Inline link/image: [label](url "title")
                if bytes.get(after) == Some(&b'(') {
                    if let Some(close_p) = find_cached(line, b')', after + 1, &mut next_rp) {
                        let inner = &line[after + 1..close_p];
                        if let Some(url) = strip_link_title(inner) {
                            if is_image {
                                out.push('!');
                            }
                            out.push('[');
                            out.push_str(label);
                            out.push_str("](");
                            out.push_str(url);
                            out.push(')');
                            i = close_p + 1;
                            continue;
                        }
                    }
                }

                // Reference link: [text][ref] or [ref][]
                if !is_image && bytes.get(after) == Some(&b'[') {
                    if let Some(close_r) = find_cached(line, b']', after + 1, &mut next_rb) {
                        let ref_key = &line[after + 1..close_r];
                        let lookup = if ref_key.is_empty() { label } else { ref_key };
                        if let Some(url) = refs.get(&lookup.to_ascii_lowercase()) {
                            out.push('[');
                            out.push_str(label);
                            out.push_str("](");
                            out.push_str(url);
                            out.push(')');
                            i = close_r + 1;
                            continue;
                        }
                    }
                }

                // Shortcut reference link: [ref]
                if !is_image && !label.is_empty() {
                    if let Some(url) = refs.get(&label.to_ascii_lowercase()) {
                        out.push('[');
                        out.push_str(label);
                        out.push_str("](");
                        out.push_str(url);
                        out.push(')');
                        i = after;
                        continue;
                    }
                }
            }
        }

        // _italic_ and __bold__ at word boundaries.
        if bytes[i] == b'_' {
            let run = bytes[i..].iter().take_while(|&&b| b == b'_').count();
            let opens = (run == 1 || run == 2)
                && is_opening_boundary(line[..i].chars().next_back())
                && line[i + run..]
                    .chars()
                    .next()
                    .is_some_and(|c| !c.is_whitespace());
            let no_more = if run == 1 { no_close_us1 } else { no_close_us2 };
            if opens && !no_more {
                if let Some(close_rel) = closing_underscores(&line[i + run..], run) {
                    let inner = &line[i + run..i + run + close_rel];
                    let mark = if run == 1 { "*" } else { "**" };
                    out.push_str(mark);
                    out.push_str(inner);
                    out.push_str(mark);
                    i += run + close_rel + run;
                    continue;
                } else if run == 1 {
                    no_close_us1 = true;
                } else {
                    no_close_us2 = true;
                }
            }
            out.push_str(&line[i..i + run]);
            i += run;
            continue;
        }

        let ch = line[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn find_matching_backticks(rest: &str, run: usize) -> Option<usize> {
    let bytes = rest.as_bytes();
    let mut j = 0;
    while j < bytes.len() {
        if bytes[j] == b'`' {
            let len = bytes[j..].iter().take_while(|&&b| b == b'`').count();
            if len == run {
                return Some(j);
            }
            j += len;
        } else {
            j += 1;
        }
    }
    None
}

fn convert_autolink(inner: &str) -> Option<String> {
    if inner.is_empty() || inner.bytes().any(|b| b.is_ascii_whitespace()) {
        return None;
    }
    if inner.starts_with("http://") || inner.starts_with("https://") {
        return Some(format!("[{inner}]({inner})"));
    }
    if let Some(email) = inner.strip_prefix("mailto:") {
        return (!email.is_empty()).then(|| format!("[{email}]({inner})"));
    }
    if let Some((local, domain)) = inner.split_once('@') {
        if !local.is_empty() && !domain.is_empty() && !domain.contains('@') && domain.contains('.')
        {
            return Some(format!("[{inner}](mailto:{inner})"));
        }
    }
    None
}

fn strip_link_title(inner: &str) -> Option<&str> {
    let trimmed = inner.trim();
    let (target, rest) = trimmed.split_once(char::is_whitespace)?;
    let title = rest.trim_start();
    let has_title = (title.starts_with('"') && title.ends_with('"') && title.len() >= 2)
        || (title.starts_with('\'') && title.ends_with('\'') && title.len() >= 2);
    (has_title && !target.is_empty()).then_some(target)
}

fn is_opening_boundary(before: Option<char>) -> bool {
    match before {
        None => true,
        Some(c) => c.is_whitespace() || matches!(c, '(' | '[' | '{' | '"' | '\'' | '*'),
    }
}

fn is_closing_boundary(after: Option<char>) -> bool {
    match after {
        None => true,
        Some(c) => {
            c.is_whitespace()
                || matches!(
                    c,
                    ')' | ']' | '}' | '"' | '\'' | '.' | ',' | ';' | ':' | '!' | '?' | '*'
                )
        }
    }
}

fn closing_underscores(rest: &str, run: usize) -> Option<usize> {
    let bytes = rest.as_bytes();
    let mut j = 0;
    while j < bytes.len() {
        if bytes[j] == b'\\' {
            j += 2;
            continue;
        }
        if bytes[j] == b'_' {
            let start = j;
            while j < bytes.len() && bytes[j] == b'_' {
                j += 1;
            }
            let touches_text = rest[..start]
                .chars()
                .next_back()
                .is_some_and(|c| !c.is_whitespace());
            if j - start == run && touches_text && is_closing_boundary(rest[j..].chars().next()) {
                return Some(start);
            }
        } else {
            j += 1;
        }
    }
    None
}
