# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T7.6 PDF tables (rescoped: pin table extraction + regression fixture/test)
**Round:** 2
**Verdict:** APPROVE

## Checks run

Reviewed `git show HEAD` (bb8e261) against the round 1 findings.

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS, zero warnings |
| `cargo test --workspace` | PASS: 12 CLI, 69 core unit, 6 parity, 8 doc tests |

Round 1 behaviour checks still stand, because this round changes only a comment, one test assertion, a test-file reorder and docs. Those checks were: no regressions on the five existing PDF fixtures, no false positives on the synthetic prose/list/callout PDFs, and no slowdown.

## Previous findings verified

| Round 1 finding | Result |
|---|---|
| 1 BLOCKING: no-op change described as a feature | FIXED. The comment now says the line pins pdf_oxide's default against upgrades, and the HANDOFF round-2 note says the same |
| 2 BLOCKING: borderless premise unproven | FIXED by rescope. T7.6 now reads "pinned on; ruled/zebra/simple borderless → Markdown tables; regression fixture + test". Messy real-world tables are filed as T7.13 (public, non-reportlab PDFs) |
| 3 Doc comment attached to the wrong const | FIXED. `UPSTREAM_WRONG` and `FLOORS` each have their own comment |
| 4 Test should assert the title | FIXED. The test now asserts `md.contains("Harvest Table")` |

## Remaining notes (non-blocking)

1. **CHANGELOG wording.** "PDF: ruled tables become Markdown tables" sits under `[Unreleased]`, but `CHANGELOG.md` already lists `[0.1.0] - 2026-12-18` as "First public release" with native PDF. pdf_oxide's table extraction was on by default there, so the behaviour isn't new since 0.1.0. The Builder argues 0.1.0 is not actually released (there is no local `v0.1.0` tag). If that's true, the entry is harmless. If 0.1.0 is out, move the line into 0.1.0's notes or drop it. Also, a stray blank line splits the `### Added` list under `[Unreleased]`.
2. **Process.** T7.6 was ticked `[x]` in TASKS.md before this APPROVE. The definition of done puts the tick after approval. Harmless now.
