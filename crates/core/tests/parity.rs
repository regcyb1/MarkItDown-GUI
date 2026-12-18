//! Parity harness (SPEC §4): native output vs Python MarkItDown goldens.
//! Prints a score table; fails only for formats where `Format::native_default()` is true.
//! Regenerate goldens with `scripts/make_golden.sh`.

use std::path::Path;

use docdrop_core::{detect_format, ConvertOptions, Converter, NativeBackend};

/// Formats with `Format::native_default()` must have every fixture score
/// >= THRESHOLD and pass structure checks.
const THRESHOLD: f64 = 0.90;

/// Markdown-equivalent normalisation: trim, collapse spaces, drop blank lines,
/// unify list bullets and table separator rows.
fn normalize(md: &str) -> Vec<String> {
    md.lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .map(|l| {
            if is_table_sep(&l) {
                "|---|".to_string()
            } else if let Some(rest) = l.strip_prefix("* ").or_else(|| l.strip_prefix("+ ")) {
                format!("- {rest}")
            } else {
                l
            }
        })
        .collect()
}

fn is_table_sep(l: &str) -> bool {
    l.starts_with('|') && l.contains('-') && l.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

/// difflib-style ratio: 2 * LCS / (len_a + len_b), over normalised lines.
fn similarity(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let mut dp = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 0..a.len() {
        for j in 0..b.len() {
            dp[i + 1][j + 1] = if a[i] == b[j] {
                dp[i][j] + 1
            } else {
                dp[i][j + 1].max(dp[i + 1][j])
            };
        }
    }
    2.0 * dp[a.len()][b.len()] as f64 / (a.len() + b.len()) as f64
}

#[derive(Debug, PartialEq)]
struct Structure {
    headings: usize,
    table_rows: usize,
    list_items: usize,
}

fn structure(lines: &[String]) -> Structure {
    let count = |f: &dyn Fn(&str) -> bool| lines.iter().filter(|l| f(l)).count();
    Structure {
        headings: count(&|l| l.starts_with('#')),
        table_rows: count(&|l| l.starts_with('|') && !is_table_sep(l)),
        list_items: count(&|l| l.starts_with("- ")),
    }
}

#[test]
fn parity_against_golden() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let opts = ConvertOptions::default();
    let mut goldens: Vec<_> = std::fs::read_dir(root.join("golden"))
        .unwrap()
        .flat_map(|d| std::fs::read_dir(d.unwrap().path()).unwrap())
        .map(|e| e.unwrap().path())
        .collect();
    goldens.sort();
    let (mut rows, mut failures) = (Vec::new(), Vec::new());
    for golden in goldens {
        let fmt = golden
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        let stem = golden.file_stem().unwrap().to_str().unwrap().to_owned();
        let bytes = std::fs::read(root.join(&fmt).join(format!("{stem}.{fmt}"))).unwrap();
        let format = detect_format(&bytes, Some(&fmt));
        if !NativeBackend.supports(format) {
            continue;
        }
        let native = NativeBackend
            .convert(&bytes, format, Some(&fmt), &opts)
            .unwrap();
        let a = normalize(&native.markdown);
        let b = normalize(&std::fs::read_to_string(&golden).unwrap());
        let score = similarity(&a, &b);
        let (sa, sb) = (structure(&a), structure(&b));
        let ok = sa == sb;
        let verdict = if ok { "ok" } else { "MISMATCH" };
        rows.push(format!(
            "{fmt:<5} {stem:<10} {score:>5.3}  {verdict:<8} native={sa:?} golden={sb:?}"
        ));
        if format.native_default() && (score < THRESHOLD || !ok) {
            failures.push(format!("{fmt}/{stem}: score {score:.3}, structure ok={ok}"));
        }
    }
    eprintln!("\nformat fixture    score  structure\n{}", rows.join("\n"));
    assert!(!rows.is_empty(), "no golden files found");
    assert!(
        failures.is_empty(),
        "native-default formats below parity:\n{}",
        failures.join("\n")
    );
}

#[test]
fn normalize_and_similarity() {
    let a = normalize("# T\n\n* x\n|a|b|\n|---|---|\n");
    let b = normalize("# T\n- x\n| a | b |\n| --- | --- |");
    assert_eq!(a[1], b[1]);
    assert_eq!(a[3], b[3]);
    assert!((similarity(&a, &a) - 1.0).abs() < 1e-9);
    assert_eq!(similarity(&a, &[]), 0.0);
    assert_eq!(
        structure(&a),
        Structure {
            headings: 1,
            table_rows: 1,
            list_items: 1
        }
    );
}
