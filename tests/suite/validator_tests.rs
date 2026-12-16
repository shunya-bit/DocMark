//! Validator and `check()` tests.

use docmark_core::{check, parse, Code};

/// Helper: the error codes `check` finds.
fn codes(source: &str) -> Vec<Code> {
    check(source).1.iter().map(|d| d.code).collect()
}

#[test]
fn duplicate_ids_are_reported_at_the_second_heading() {
    let source = "# A {#x}\n\n## B {#x}\n";
    let (_, errors) = check(source);
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].code, Code::DM020);
    assert_eq!(errors[0].span.start, 10);
}

#[test]
fn different_or_missing_ids_are_fine() {
    assert!(codes("# A {#x}\n\n# B {#y}\n\n# C\n\n# D\n").is_empty());
}

#[test]
fn duplicates_are_found_inside_containers() {
    let source = "\
# Top {#x}

:::callout [type=\"tip\"]
## In callout {#x}
:::

::::columns
- ## not a heading, a list item
+++
# In column {#x}
::::
";
    // The callout and the column both repeat `x`.
    assert_eq!(codes(source), [Code::DM020, Code::DM020]);
}

#[test]
fn check_sorts_problems_by_position() {
    // The DM031 is on line 4, but the duplicate id on line 2 comes first.
    let source = "# A {#x}\n# B {#x}\n\n:::callout\nHi\n:::\n";
    assert_eq!(codes(source), [Code::DM020, Code::DM031]);
}

#[test]
fn parse_alone_does_not_run_the_validator() {
    assert!(parse("# A {#x}\n# B {#x}\n").1.is_empty());
}
