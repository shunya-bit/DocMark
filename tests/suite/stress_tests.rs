use std::time::{Duration, Instant};

use docmark_core::{format_docmark, import_markdown};

fn repeat_to_bytes(pattern: &str, target_bytes: usize) -> String {
    let reps = (target_bytes / pattern.len()).max(1);
    let mut s = String::with_capacity(reps * pattern.len());
    for _ in 0..reps {
        s.push_str(pattern);
    }
    s
}

fn run_case(name: &str, input: String, budget: Duration) {
    let t0 = Instant::now();
    let imported = import_markdown(&input);
    let import_dt = t0.elapsed();
    drop(input);

    let t1 = Instant::now();
    let formatted = format_docmark(&imported);
    let fmt_dt = t1.elapsed();
    drop(imported);

    let formatted_again = format_docmark(&formatted);
    assert_eq!(formatted, formatted_again, "fmt not idempotent on {name}");
    drop(formatted_again);
    drop(formatted);

    eprintln!("{name:<26} import={import_dt:>9.2?}  fmt={fmt_dt:>9.2?}");
    assert!(
        import_dt < budget,
        "{name} import took {import_dt:?} (budget {budget:?})"
    );
    assert!(
        fmt_dt < budget,
        "{name} fmt took {fmt_dt:?} (budget {budget:?})"
    );
}

#[test]
fn hostile_import_and_format_stay_fast_and_never_panic() {
    let default_mb = if cfg!(debug_assertions) { 1 } else { 10 };
    let mb: usize = std::env::var("STRESS_MB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default_mb);
    let target = mb * 1_000_000;
    let budget = Duration::from_secs((mb as u64).max(5) * 2);

    let img_closed = format!("{}{}", '!', "[alt](https://example.com \"t\") ");
    let img_open = format!("{}{}", '!', "[alt");

    eprintln!("stress target: {mb} MB per case");

    // Original hostile cases
    run_case("many open links", repeat_to_bytes("[a](", target), budget);
    run_case("many open brackets", repeat_to_bytes("[", target), budget);
    run_case("many open angles", repeat_to_bytes("<", target), budget);
    run_case(
        "many angle autolinks",
        repeat_to_bytes("<https://example.com ", target),
        budget,
    );
    run_case("many underscores", repeat_to_bytes("_a ", target), budget);
    run_case(
        "many double underscores",
        repeat_to_bytes("__a ", target),
        budget,
    );
    run_case("many backticks", repeat_to_bytes("`", target), budget);
    run_case("many backslashes", repeat_to_bytes("\\", target), budget);
    run_case(
        "many fences",
        repeat_to_bytes("\x60\x60\x60\n", target),
        budget,
    );
    run_case(
        "many table seps",
        repeat_to_bytes("| --- | --- |\n", target),
        budget,
    );
    run_case(
        "many raw code opens",
        repeat_to_bytes(":::code\n", target),
        budget,
    );
    run_case("many blank lines", repeat_to_bytes("\n", target), budget);
    run_case(
        "many headings",
        repeat_to_bytes("# heading\n", target),
        budget,
    );
    run_case(
        "unclosed yaml",
        format!("---\n{}", repeat_to_bytes("a: b\n", target)),
        budget,
    );
    run_case(
        "unclosed meta",
        format!("@meta {{\n{}", repeat_to_bytes("  a: \"b\"\n", target)),
        budget,
    );
    run_case(
        "unicode and controls",
        repeat_to_bytes("é\u{202e}x\r\n", target),
        budget,
    );
    run_case("single huge line", repeat_to_bytes("a", target), budget);
    run_case(
        "indented storm",
        repeat_to_bytes("    code\n", target),
        budget,
    );
    run_case(
        "ref link storm",
        repeat_to_bytes("[a][b]\n", target),
        budget,
    );

    // Additional edge-case stressors
    run_case(
        "trailing gt trap",
        format!("{}>", repeat_to_bytes("<https://example.com ", target)),
        budget,
    );
    run_case(
        "trailing bracket trap",
        format!("{}])", repeat_to_bytes("[a](x ", target)),
        budget,
    );
    run_case(
        "many closed images",
        repeat_to_bytes(&img_closed, target),
        budget,
    );
    run_case(
        "many open images",
        repeat_to_bytes(&img_open, target),
        budget,
    );
    run_case(
        "mixed backtick runs",
        repeat_to_bytes("` `` \x60\x60\x60 ```` ", target),
        budget,
    );
    run_case(
        "many valid ref links",
        format!(
            "{}\n[a]: https://example.com\n",
            repeat_to_bytes("[a] ", target)
        ),
        budget,
    );
    run_case(
        "many email autolinks",
        repeat_to_bytes("<a@b.co> ", target),
        budget,
    );
    run_case(
        "many setext underlines",
        repeat_to_bytes("Title\n===\n", target),
        budget,
    );
    run_case(
        "many trailing backslashes",
        repeat_to_bytes("line\\\n", target),
        budget,
    );
    run_case(
        "mixed inline chaos",
        repeat_to_bytes(
            "_a __b [c](d \"e\") [https://x.io](https://x.io) `f` \\_g\\_\n",
            target,
        ),
        budget,
    );
    run_case("many crlf blanks", repeat_to_bytes("\r\n", target), budget);
    run_case(
        "huge meta value",
        format!("---\ntitle: {}\n---\n", repeat_to_bytes("a", target)),
        budget,
    );
}
