//! Robustness tests: thousands of random, ugly inputs.
//!
//! A tiny random generator (see `tests/lib.rs`) builds documents from
//! fragments that are likely to confuse the parser, and every result must
//! satisfy a few rules:
//!   1. No panic, and the run finishes (so parsing always makes progress).
//!   2. The same input always gives the same output.
//!   3. Every span lies inside the file and on a character boundary.
//!   4. The source under each inline node looks like it (a link starts
//!      with `[` and ends with `)`, and so on).
//!
//! A failure prints the exact input so it can be replayed.

use docmark_core::check;
use docmark_tests::{all_spans, check_inline_markers, random_source, Rng};

#[test]
fn random_documents_never_break_the_rules() {
    let mut rng = Rng::new(0x9E37_79B9_7F4A_7C15);
    for round in 0..4_000 {
        let source = random_source(&mut rng);
        let (doc, problems) = check(&source);

        // Rule 2: determinism.
        let (doc2, problems2) = check(&source);
        assert!(
            doc == doc2 && problems == problems2,
            "round {round}: not deterministic for {source:?}"
        );

        // Rule 4: the text under each inline node looks like the node.
        if let Err(message) = check_inline_markers(&source, &doc) {
            panic!("round {round}: {message} in {source:?}");
        }

        // Rule 3: spans are valid.
        for span in all_spans(&doc, &problems) {
            let (start, end) = (span.start as usize, span.end as usize);
            assert!(
                start <= end
                    && end <= source.len()
                    && source.is_char_boundary(start)
                    && source.is_char_boundary(end),
                "round {round}: bad span {span:?} for {source:?}"
            );
        }
    }
}

#[test]
fn deep_and_repetitive_input_is_handled() {
    let big: Vec<String> = vec![
        ":::callout [type=\"tip\"]\n".repeat(50_000),
        "- x\n  - x\n".repeat(20_000),
        "**a *b `c [d](e)".repeat(10_000),
        "::::columns\n:::code\n".repeat(10_000),
        "# h {#same}\n".repeat(50_000),
        "|".repeat(200_000),
    ];
    for source in &big {
        let (doc, problems) = check(source);
        for span in all_spans(&doc, &problems) {
            assert!(span.end as usize <= source.len());
        }
    }
}
