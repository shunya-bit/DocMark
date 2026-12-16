//! Validator: checks that apply to the whole document.
//!
//! The parser already reports mistakes it can see in one place (bad
//! tables, unknown callout types, ...). This stage reports mistakes that
//! need the full tree, such as two headings sharing one id.

use crate::ast::{Block, Document};
use crate::diagnostic::{Code, Diagnostic};
use std::collections::HashSet;

/// Look for problems in a parsed document.
pub fn validate(doc: &Document) -> Vec<Diagnostic> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    visit(&doc.blocks, &mut seen, &mut found);
    found
}

/// Walk the blocks in document order, including nested ones.
/// `seen` holds every heading id met so far.
fn visit<'a>(blocks: &'a [Block], seen: &mut HashSet<&'a str>, found: &mut Vec<Diagnostic>) {
    for block in blocks {
        match block {
            Block::Heading {
                id: Some(id), span, ..
            } => {
                // `insert` returns false when the id was already there.
                if !seen.insert(id.as_str()) {
                    let message = format!("Duplicate heading id `{id}`");
                    found.push(Diagnostic::error(Code::DM020, message, *span));
                }
            }
            // Headings can hide inside containers, so look there too.
            Block::Callout { children, .. } => visit(children, seen, found),
            Block::Columns { columns, .. } => {
                for column in columns {
                    visit(column, seen, found);
                }
            }
            Block::List { items, .. } => {
                for item in items {
                    visit(item, seen, found);
                }
            }
            _ => {}
        }
    }
}
