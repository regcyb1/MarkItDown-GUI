# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T7.11 Blank output
**Round:** 1
**Verdict:** CHANGES REQUESTED

## Checks run

Reviewed `git show HEAD` (8e92521) on `task/T7.11-empty-output`.

| Check | Result |
|---|---|
| Root `cargo fmt --all -- --check` | PASS |
| Root `cargo clippy --workspace --all-targets -- -D warnings` | PASS, zero warnings |
| Root `cargo test --workspace` | PASS: 10 CLI, 57 core unit, 6 parity, 8 doc tests |
| App `cargo clippy --all-targets -- -D warnings` / `cargo test` | PASS / 7 tests |
| `cd app && npm test` | PASS: 1 test |
| Manual: `docdrop watch in -o out --no-ocr --backend native`, then drop `fixtures/pdf/scanned.pdf` into `in` | **Wrote a 0-byte `out/scanned.md`** and logged `ok` (finding 1) |

## Acceptance criteria

| Part | Assessment |
|---|---|
| Core warns, with an Auto hint when forced MarkItDown finds nothing | Met. Wording is wrong in one case (finding 2) |
| CLI reports a failure | Met for `docdrop <files>`. **Not met for `docdrop watch`** (finding 1) |
| App shows the reason, no empty save | Met. `convertItem` throws before `saveItem`, so watch-mode `autoSave` items are skipped too. Failed items keep Save/Copy disabled (`renderPreview` only uses `done` items), and Save all only counts `done` |

Other paths checked:
- **Rescue path:** still correct. `let mut r = self.python.convert(...)?` keeps the python error on failure and adds the "built-in converter failed" warning on success.
- **`other => other?`:** returns native or python errors unchanged before the blank check, so errors are never turned into blank successes.

## Findings

**1. BLOCKING — `docdrop watch` still writes empty `.md` files.** `crates/cli/src/watch.rs:48-50`
- Problem: the watch loop calls `convert_file(...).and_then(|r| write_markdown(&job, output, &r.markdown))` directly. The new blank check is only in `convert_one` (`main.rs:141`), so watch skips it.
- Failure: reproduced. Dropping a scanned PDF into a watched folder (OCR off) creates a 0-byte `scanned.md` and logs `ok …`. With `--backend python` and the user's broken-font PDFs, it gives the same 1-byte/empty files T7.11 is meant to stop.
- Fix: put the check where both paths share it. Either have `write_markdown` refuse blank markdown (`main.rs:163`), or add a helper `fn non_blank(r: ConvertResult) -> Result<ConvertResult>` called from both `convert_one` and `watch.rs`. Add a test: unit-test the shared helper, or add a watch test like the existing `watch_converts_new_file`.

**2. SUGGESTION — The "Use Auto" hint appears when the user already chose Auto.** `crates/core/src/router.rs:50`
- Problem: the condition is `r.backend_used == "python" && self.native.supports(format)`. Under Auto, if native fails (`ConversionFailed`) and the MarkItDown rescue returns blank, `backend_used` is `"python"` and native supports the format.
- Failure: an Auto user gets "The built-in converter failed (…); MarkItDown was used instead." followed by "MarkItDown found no text. Use the Auto (built-in) converter…", which tells them to switch to the setting they are already on.
- Fix: test the user's choice, not the backend that ran: `opts.backend == BackendChoice::Python && self.native.supports(format)`. Add a router test for Auto, failing native, and blank fake python.

**3. SUGGESTION — `--stdout` with blank output is a silent success.** `crates/cli/src/main.rs:132-138`
- Problem: in stdout mode, blank output prints a lone newline, logs `ok`, exits 0, and never shows the warnings (stdout mode drops warnings entirely).
- Failure: `docdrop scanned.pdf --stdout --no-ocr | llm …` sends an empty prompt with no explanation.
- Fix: in stdout mode, `eprintln!` the warnings, or apply the same blank → failure rule before printing. Either is fine; the task text only covers writing files, so this is non-blocking.

## Scope and security check

The change is limited to router, CLI and app UI, plus tests and a new task, T7.12, added to TASKS. No new `unwrap`/`panic`/`println` in core. `NO_TEXT_PYTHON` is a new public const with a doc comment.

## Summary

CHANGES REQUESTED. The CLI `watch` subcommand still writes empty `.md` files (reproduced), so "never write an empty .md" is not met. Two suggestions: the Auto hint shows when the user already chose Auto, and blank `--stdout` output fails silently. Only `docs/REVIEW.md` was modified by this review.
