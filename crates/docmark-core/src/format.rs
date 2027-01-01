//! Canonical, idempotent formatter for DocMark (`.dmk`) documents.
//!
//! Leaves raw blocks (`:::code`, `:::math`, `:::table`) verbatim while
//! normalizing line endings, trailing whitespace, blank-line runs, heading
//! spacing, and `@meta` entry indentation.

/// Format a DocMark document string into canonical style.
///
/// Idempotent: calling `format_docmark` on its own output produces the exact
/// same string.
pub fn format_docmark(input: &str) -> String {
    let normalized = input
        .strip_prefix('\u{feff}')
        .unwrap_or(input)
        .replace("\r\n", "\n")
        .replace('\r', "\n");

    let lines: Vec<&str> = normalized.split('\n').collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut in_raw = false;
    let mut in_meta = false;
    let mut blank_run = false;

    for raw in lines {
        if in_raw {
            out.push(raw.to_string());
            if raw.trim() == ":::" {
                in_raw = false;
            }
            blank_run = false;
            continue;
        }

        let trimmed_end = raw.trim_end_matches([' ', '\t']);
        let trimmed = trimmed_end.trim();

        if in_meta {
            if trimmed == "}" {
                out.push("}".to_string());
                in_meta = false;
                blank_run = false;
            } else if trimmed.is_empty() {
                if !blank_run {
                    out.push(String::new());
                    blank_run = true;
                }
            } else {
                out.push(format!("  {trimmed}"));
                blank_run = false;
            }
            continue;
        }

        if trimmed.is_empty() {
            if !out.is_empty() && !blank_run {
                out.push(String::new());
                blank_run = true;
            }
            continue;
        }

        blank_run = false;

        if is_raw_block_open(trimmed) {
            out.push(trimmed_end.to_string());
            in_raw = true;
            continue;
        }

        if is_meta_open(trimmed) {
            if trimmed.ends_with('}') && trimmed.len() > 7 {
                out.push(trimmed.to_string());
            } else {
                out.push("@meta {".to_string());
                in_meta = true;
            }
            continue;
        }

        if let Some(formatted_heading) = format_heading(trimmed_end) {
            out.push(formatted_heading);
            continue;
        }

        out.push(trimmed_end.to_string());
    }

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

fn is_raw_block_open(trimmed: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix(":::") else {
        return false;
    };
    matches!(
        rest.split_whitespace().next(),
        Some("code" | "math" | "table")
    )
}

fn is_meta_open(trimmed: &str) -> bool {
    if let Some(rest) = trimmed.strip_prefix("@meta") {
        let after = rest.trim_start();
        after.starts_with('{')
    } else {
        false
    }
}

fn format_heading(line: &str) -> Option<String> {
    let lead_spaces = line.len() - line.trim_start_matches(' ').len();
    let rest = &line[lead_spaces..];
    let hashes = rest.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let after = &rest[hashes..];
    if !after.starts_with([' ', '\t']) {
        return None;
    }
    let indent = &line[..lead_spaces];
    let title = after.trim();
    Some(format!("{indent}{} {title}", "#".repeat(hashes)))
}
