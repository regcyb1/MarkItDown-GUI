//! Parity harness (SPEC §4): native output vs Python MarkItDown goldens.
//! Prints a score table. Since ADR-007 native is the default for every format it
//! reads, so this is a regression guard: each format has a floor (score, and
//! whether structure must match) set from measured results. Raise floors as
//! native output improves; never lower one without a DECISIONS.md note.
//! Regenerate goldens with `scripts/make_golden.sh`.

use std::path::{Path, PathBuf};

use docdrop_core::{detect_format, ConvertOptions, Converter, NativeBackend};

/// SPEC §4 "good parity" level (used by the helper tests).
const THRESHOLD: f64 = 0.90;

/// (fixture folder, minimum similarity, structure must equal the golden).
/// Upstream's PDF/image output is the weaker one (`(cid:127)` bullets, split
/// tables), so low PDF scores are expected; see ADR-007.
/// Fixtures where MarkItDown's own output is wrong, so similarity to it is
/// meaningless: (format, stem, why). Our behaviour there is pinned by unit tests.
const UPSTREAM_WRONG: &[(&str, &str, &str)] = &[(
    "pdf",
    "tables",
    "MarkItDown splits the ruled table into one cell per line; we emit a Markdown table",
)];

const FLOORS: &[(&str, f64, bool)] = &[
    ("csv", 1.0, true),
    ("docx", 0.6, false),
    ("epub", 0.6, false),
    ("ipynb", 1.0, true),
    ("html", 1.0, true),
    ("jpg", 0.9, false),
    ("json", 0.65, true),
    ("pdf", 0.05, false),
    ("png", 1.0, true),
    ("pptx", 0.5, false),
    ("py", 0.8, true),
    ("rss", 0.7, true),
    ("txt", 1.0, true),
    ("xls", 0.8, true),
    ("xlsx", 0.8, true),
    // MarkItDown echoes XML raw; we pretty-print it in a fenced block.
    ("xml", 0.4, true),
    ("zip", 0.5, false),
];

/// Markdown-equivalent normalisation: trim, collapse spaces, drop blank lines,
/// unify list bullets and table separator rows.
fn normalize(md: &str) -> Vec<String> {
    lines_with_blanks(md)
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect()
}

/// Normalised lines with blank lines kept (as ""), so block boundaries
/// survive for structure counting: two tables split by a blank line stay two.
fn lines_with_blanks(md: &str) -> Vec<String> {
    md.lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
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
    tables: usize,
    table_rows: usize,
    list_items: usize,
}

fn is_table_row(l: &str) -> bool {
    l.starts_with('|')
}

/// `- x` (bullets are normalised to `-`) or `1. x` / `1) x`.
fn is_list_item(l: &str) -> bool {
    let digits = l.chars().take_while(char::is_ascii_digit).count();
    l.starts_with("- ")
        || (digits > 0 && (l[digits..].starts_with(". ") || l[digits..].starts_with(") ")))
}

fn structure(lines: &[String]) -> Structure {
    let count = |f: &dyn Fn(&str) -> bool| lines.iter().filter(|l| f(l)).count();
    // A table starts at a table row whose previous line is not one.
    let tables = (0..lines.len())
        .filter(|&i| is_table_row(&lines[i]) && (i == 0 || !is_table_row(&lines[i - 1])))
        .count();
    Structure {
        headings: count(&|l| l.starts_with('#')),
        tables,
        table_rows: count(&|l| is_table_row(l) && !is_table_sep(l)),
        list_items: count(&is_list_item),
    }
}

/// One source fixture and its golden Markdown.
struct Case {
    fmt: String,
    stem: String,
    src: PathBuf,
    golden: PathBuf,
}

/// Every source fixture must have a golden, and every native-default format
/// must have at least one fixture. Discovery starts from sources, so a missing
/// golden is an error rather than a silently skipped check.
fn collect_cases(root: &Path) -> Result<Vec<Case>, String> {
    let mut cases = Vec::new();
    for dir in std::fs::read_dir(root).map_err(|e| e.to_string())? {
        let dir = dir.map_err(|e| e.to_string())?.path();
        let fmt = dir.file_name().unwrap().to_string_lossy().into_owned();
        if !dir.is_dir() || fmt == "golden" {
            continue;
        }
        for f in std::fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let src = f.map_err(|e| e.to_string())?.path();
            let stem = src.file_stem().unwrap().to_string_lossy().into_owned();
            let golden = root.join("golden").join(&fmt).join(format!("{stem}.md"));
            if !golden.is_file() {
                return Err(format!("missing golden {}", golden.display()));
            }
            cases.push(Case {
                fmt: fmt.clone(),
                stem,
                src,
                golden,
            });
        }
    }
    cases.sort_by(|a, b| (&a.fmt, &a.stem).cmp(&(&b.fmt, &b.stem)));
    for (fmt, _, _) in FLOORS {
        if !cases.iter().any(|c| c.fmt == *fmt) {
            return Err(format!("format {fmt} has a floor but no fixture"));
        }
    }
    Ok(cases)
}

#[test]
fn parity_against_golden() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    // Upstream has no OCR, so compare like for like; OCR has its own tests.
    let opts = ConvertOptions {
        ocr: false,
        ..Default::default()
    };
    let (mut rows, mut failures) = (Vec::new(), Vec::new());
    for c in collect_cases(&root).unwrap() {
        let bytes = std::fs::read(&c.src).unwrap();
        let format = detect_format(&bytes, Some(&c.fmt));
        if !NativeBackend.supports(format) {
            continue;
        }
        let native = NativeBackend
            .convert(&bytes, format, Some(&c.fmt), &opts)
            .unwrap();
        let golden = std::fs::read_to_string(&c.golden).unwrap();
        let score = similarity(&normalize(&native.markdown), &normalize(&golden));
        let sa = structure(&lines_with_blanks(&native.markdown));
        let sb = structure(&lines_with_blanks(&golden));
        let ok = sa == sb;
        let verdict = if ok { "ok" } else { "MISMATCH" };
        let (fmt, stem) = (&c.fmt, &c.stem);
        rows.push(format!(
            "{fmt:<5} {stem:<10} {score:>5.3}  {verdict:<8} native={sa:?} golden={sb:?}"
        ));
        if UPSTREAM_WRONG
            .iter()
            .any(|w| w.0 == fmt.as_str() && w.1 == stem.as_str())
        {
            continue;
        }
        let Some(&(_, floor, need_structure)) = FLOORS.iter().find(|f| f.0 == fmt.as_str()) else {
            failures.push(format!("{fmt}: no floor in FLOORS"));
            continue;
        };
        if score < floor || (need_structure && !ok) {
            failures.push(format!(
                "{fmt}/{stem}: score {score:.3} (floor {floor}), structure ok={ok}"
            ));
        }
    }
    eprintln!("\nformat fixture    score  structure\n{}", rows.join("\n"));
    assert!(
        failures.is_empty(),
        "native output regressed:\n{}",
        failures.join("\n")
    );
}

#[test]
fn missing_golden_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("html")).unwrap();
    std::fs::create_dir_all(dir.path().join("golden")).unwrap();
    std::fs::write(dir.path().join("html/a.html"), "<p>x</p>").unwrap();
    let err = collect_cases(dir.path()).err().unwrap();
    assert!(err.contains("missing golden"), "{err}");
}

#[test]
fn floor_format_without_fixture_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("golden")).unwrap();
    let err = collect_cases(dir.path()).err().unwrap();
    assert!(err.contains("no fixture"), "{err}");
}

#[test]
fn structure_catches_lost_ordered_item_and_table() {
    let prose: String = (0..20).map(|i| format!("Line {i}\n")).collect();
    let a = normalize(&prose);
    let b = normalize(&format!("{prose}1. Lost item\n"));
    assert!(similarity(&a, &b) >= THRESHOLD);
    assert_ne!(structure(&a), structure(&b));
    // Same rows, but split into two tables.
    let one = lines_with_blanks("| a |\n|---|\n| b |\n| c |\n");
    let two = lines_with_blanks("| a |\n|---|\n| b |\ntext\n| c |\n");
    assert_eq!(structure(&one).tables, 1);
    assert_eq!(structure(&two).tables, 2);
}

#[test]
fn structure_catches_tables_merged_across_blank_line() {
    let prose: String = (0..30).map(|i| format!("Line {i}\n")).collect();
    let golden = format!("{prose}| A |\n|---|\n| one |\n\n| B |\n|---|\n| two |\n");
    let native = format!("{prose}| A |\n|---|\n| one |\n| B |\n| two |\n");
    assert!(similarity(&normalize(&golden), &normalize(&native)) >= THRESHOLD);
    assert_eq!(structure(&lines_with_blanks(&golden)).tables, 2);
    assert_eq!(structure(&lines_with_blanks(&native)).tables, 1);
}

#[test]
fn normalize_and_similarity() {
    let a = normalize("# T\n\n* x\n|a|b|\n|---|---|\n");
    let b = normalize("# T\n- x\n| a | b |\n| --- | --- |");
    assert_eq!(a[1], b[1]);
    assert_eq!(a[3], b[3]);
    assert!((similarity(&a, &a) - 1.0).abs() < 1e-9);
    assert_eq!(similarity(&a, &[]), 0.0);
    let want = Structure {
        headings: 1,
        tables: 1,
        table_rows: 1,
        list_items: 1,
    };
    assert_eq!(structure(&a), want);
}
