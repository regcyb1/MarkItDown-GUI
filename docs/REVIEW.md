# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T7.11 Blank output
**Round:** 2
**Verdict:** APPROVE

## Checks run

Re-reviewed only the round 2 commit (`git show HEAD`, 55d28de).

| Check | Result |
|---|---|
| Root `cargo fmt --all -- --check` | PASS |
| Root `cargo clippy --workspace --all-targets -- -D warnings` | PASS, zero warnings |
| Root `cargo test --workspace` | PASS: 11 CLI (+`watch_skips_blank_results`), 57 core unit, 6 parity, 8 doc tests |
| Manual repro: `docdrop watch in -o out --no-ocr --backend native`, then drop `scanned.pdf` | Now logs `FAIL … no text found, nothing written (No text found. The PDF may be scanned; turn on OCR to read it.)`; `out/` stays empty |
| Manual: `docdrop scanned.pdf --stdout --no-ocr --backend native` | Prints a blank line, the warning on stderr, `ok`, exit 0 |

The app was not re-run: this commit does not touch `app/`, and round 1 already verified the app path.

## Previous findings verified

| Round-1 finding | Result |
|---|---|
| 1 BLOCKING: `watch` writes empty `.md` | FIXED. The blank check is now inside `write_markdown` (`main.rs`), which both `convert_one` and `watch.rs` call. The new test drops a blank PDF and a CSV together and asserts that only `drop.md` appears. My repro confirms it |
| 2 SUGGESTION: "Use Auto" hint under Auto rescue | FIXED. The condition is now `opts.backend == BackendChoice::Python`. The test adds an Auto case (broken PDF rescued by blank fake python) and asserts the hint is absent |
| 3 SUGGESTION: silent blank `--stdout` | FIXED as proposed. Warnings now go to stderr in stdout mode; stdout stays clean for piping. Exit status is still 0, which is acceptable since the task only covers writing files |

## Findings

No blocking findings.

**NIT:** `crates/cli/src/main.rs` `write_markdown` now has two `///` summary lines, the old "Write Markdown next to the source…" and the new one. Merge them when convenient.

## Scope and security check

The changes are limited to the CLI and router plus tests. No core `unwrap`/`panic`/`println`. The watch test kills its child process on every path before asserting.

## Summary

APPROVE. All three round 1 findings are fixed and verified, including a manual re-run of the watch repro. Only `docs/REVIEW.md` was modified by this review.
