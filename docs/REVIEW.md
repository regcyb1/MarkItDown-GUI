# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T1.1–T1.6 — Core library (bundled)
**Round:** 2
**Verdict:** CHANGES REQUESTED

## Checks run
| Check | Result |
|---|---|
| cargo fmt --all -- --check | PASS |
| cargo clippy --workspace --all-targets -- -D warnings | PASS; zero warnings |
| cargo test --workspace | PASS; 36 unit tests + 6 doc tests |

All required commands ran with `CARGO_NET_OFFLINE=true`; none were blocked by sandbox/network. The installed MarkItDown PDF test passed. Additional public-API probes were compiled outside the repository against the built library. Reviewed `git diff main...HEAD` and the round-2 fix commit.

## Acceptance criteria
- [x] T1.1 — public types, defaults and error display tests present.
- [x] T1.2 — all nine fixture formats and renamed OOXML detection tested.
- [x] T1.3 — size, archive expansion and entry guards pass, including the corrected bypass and maximum-limit arithmetic.
- [x] T1.4 — all eight native formats convert with expected content/structure; direct calls enforce limits.
- [ ] T1.5 — missing-program guidance, optional real conversion, argv and timeout tests pass; timeout cleanup and overflow remain defective (findings below).
- [x] T1.6 — Auto/Native/Python paths and unavailable-backend guidance tested.

## Round-1 findings verified
| Previous # | Result |
|---|---|
| 1 — prefixed ZIP bypass | FIXED. Shared validation opens archives independently of format. Public router probes forcing Python reject prefixed DOCX with both `max_unzipped_bytes = 1` and `max_zip_entries = 0`. |
| 2 — inherited-pipe timeout | PARTIAL. The caller now receives `Timeout` after approximately one second, but descendants and reader threads are not cleaned up (finding 1). |
| 3 — direct backend limit bypass | FIXED. Both backends call shared validation; direct Python size and native archive-entry probes return the correct errors. |
| 4 — maximum ZIP limit overflow | FIXED. Saturating arithmetic and a regression test cover `u64::MAX`; a public native DOCX conversion with that limit succeeds. |

## Findings
| # | Severity | File:line | Problem | Suggested fix |
|---|---|---|---|---|
| 1 | BLOCKING | crates/core/src/converter/python.rs:122–160 | Timeout drops the receivers but leaves detached threads blocked in `read_to_end`; killing only the already-exited direct child does not close inherited pipes. A fake command `sleep 8 & echo converted; exit 0` returns `Timeout` at ~1 second while its descendant is still alive (verified with `kill -0`). Long-lived descendants retain two reader threads and their buffers per conversion, so repeated timeouts leak resources indefinitely. | Ensure timeout cancels pipe readers and cleans up subprocess descendants, using cancellable I/O and/or process-tree cleanup. Extend the regression to assert cleanup, not only elapsed time. |
| 2 | BLOCKING | crates/core/src/converter/python.rs:119 | `Instant::now() + timeout` panics for the valid public option `timeout_secs = u64::MAX`. A direct `PythonBackend` call using `/usr/bin/true` reproduces `overflow when adding duration to instant`; this new round-2 arithmetic runs after spawning the child. | Use overflow-safe elapsed-time accounting or a checked deadline with a defined non-panicking policy. Add a maximum-timeout regression and validate rejected options before spawning. |

## Scope check
- Changes stay within the bundled core tasks, supporting synthetic fixtures and documentation. API choices are recorded in ADR-004. Nested-archive protection remains explicitly tracked as T1.7.
- No explicit `unwrap()`, `expect()`, `panic!`, or `println!` occurs in executable non-test core code. Finding 2 is an implicit panic.
- Python receives a separate path argument and uses a dedicated temporary directory. No new document execution, path traversal, runtime network calls, telemetry or personal fixture data was found.
- Regression tests cover three previous defects well; the inherited-pipe test checks response time but misses resource cleanup.

## Summary
All required offline checks pass. Three round-1 findings are fixed; timeout cleanup remains incomplete, and the new deadline calculation can panic. Two blocking fixes remain.
