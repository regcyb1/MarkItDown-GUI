# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T7.1–T7.4 + T7.9 (Rust first: native PDF/images, Auto = native, OCR, tray icon)
**Round:** 2
**Verdict:** APPROVE

## Checks run

Re-reviewed the fix commit only (`git show 7768b8f`), against HANDOFF "Round 2" and the round-1 findings. OCR models are present, so the OCR tests ran.

| Check | Result |
|---|---|
| Root `cargo fmt --all -- --check` | PASS |
| Root `cargo clippy --workspace --all-targets -- -D warnings` | PASS, zero warnings |
| Root `cargo test --workspace` | PASS: 9 CLI, 56 core unit (+1 `describer_caches_and_caps_images`), 6 parity, 8 doc tests |
| App `cargo clippy --all-targets -- -D warnings` | PASS (macOS host) |
| App `cargo test` | PASS: 7 tests |
| `cd app && npm test` | PASS: 1 test |
| Repro: DOCX with one picture placed 200 times (54 KB) | 39 s wall / 177 s CPU → **0.63 s wall / 0.95 s CPU**, all 200 alt texts still filled in |
| Manual: corrupt model files, DOCX | Warning now reads `Could not start OCR: incompatible model: model has no inputs` (the real reason) |
| Manual: truncated 36 MP PNG placed 200 times (41 KB DOCX) | 2.0 s, one deduplicated warning (see suggestion below) |
| Windows/Linux app build | Not run here (only the macOS target is installed). The app CI job is on `task/T5-release`, per the coordinator |

## Previous findings verified

| Round-1 finding | Result |
|---|---|
| 1 BLOCKING: `RunEvent::Reopen` breaks Win/Linux build | FIXED. `#[cfg(target_os = "macos")]` now gates the `if let` (`main.rs:39-42`). The closure params are `_app`/`_event`, so there are no unused-variable warnings on other platforms. Confirmed by reading the code; not compiled for Windows here |
| 2 BLOCKING: Office OCR unbounded per placement | FIXED. `OcrDescriber::text_for` caches by `(len, hash)` of the image bytes and refuses new images once 300 distinct ones are cached (`OVER_BUDGET` → one warning). `MAX_OCR_IMAGES` is shared with the PDF path. The repro dropped from 177 CPU-s to under 1 s |
| 3 SUGGESTION: Linux models path | FIXED. The app passes `resource_dir()/models` as `ocr_models`. It is only the first search candidate, so dev runs still fall back to the other paths |
| 4 SUGGESTION: Windows tray double action | FIXED. `show_menu_on_left_click(cfg!(target_os = "macos"))` |
| 5 SUGGESTION: corrupt models reported as "missing" | FIXED. The describer keeps the engine error, and `office_warnings` shows the text after the `NO_MODELS` marker (verified manually) |

## Findings

No blocking findings.

**SUGGESTION: Cache failed decodes too, and count them against the budget.** `crates/core/src/ocr.rs` `text_for`. `decode(bytes)?` / `read_text(...)?` return early without writing to `done`. A picture that fails to decode is therefore decoded again at every placement and never uses up the budget. Measured: a 36 MP PNG with its deflate stream cut short, placed 200 times, costs about 10 ms per placement (2 s total). That would be about 100 s for 10,000 placements in a file of roughly 100 KB. This is roughly 100× cheaper than the round-1 problem and fits under T7.7 (native resource guard), so it is non-blocking. Fix: cache failures too (e.g. `HashMap<key, Result<Option<String>, String>>`) so each distinct image is decoded at most once.

## Scope and security check

The fix commit touches only the five findings, plus moving `MAX_OCR_IMAGES` into `ocr.rs`. No new non-test `unwrap`/`expect`/`panic!`/`println!` in core. A poisoned mutex becomes an error, not a panic. The check-then-insert on the cache lock is not atomic, but anytomd calls the describer one at a time (sync path), so the budget holds. The cache uses a fixed-key `DefaultHasher`. A deliberate collision could only swap alt text between pictures in the same document. No new network or file-path behaviour.

## Summary

APPROVE. Both round-1 blockers and all three suggestions are fixed and verified, and every check passes. One non-blocking suggestion: cache decode failures too. Only `docs/REVIEW.md` was modified by this review.
