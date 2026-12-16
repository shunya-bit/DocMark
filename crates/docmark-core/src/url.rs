//! Link safety. One rule, shared by the validator (which warns) and the
//! HTML renderer (which refuses to emit an unsafe link).

/// Is it safe to put this URL in an HTML `href`?
///
/// Allowed: `http`, `https` and `mailto` links, plus links with no scheme
/// at all (`#section`, `/path`, `page.html`, `?q=1`).
/// Everything else is refused, including `javascript:`, `data:` and
/// `vbscript:`.
pub fn is_safe_url(url: &str) -> bool {
    // Browsers ignore tabs, newlines and control characters inside a
    // scheme, so "java\tscript:" still runs code. Remove them before looking.
    let cleaned: String = url
        .chars()
        .filter(|c| !c.is_control() && !c.is_whitespace())
        .collect();

    // A scheme exists only if a ':' comes before any '/', '?' or '#'.
    // (`a/b:c` is a relative path, not a scheme.)
    match cleaned.find([':', '/', '?', '#']) {
        Some(end) if cleaned[end..].starts_with(':') => matches!(
            cleaned[..end].to_ascii_lowercase().as_str(),
            "http" | "https" | "mailto"
        ),
        _ => true,
    }
}
