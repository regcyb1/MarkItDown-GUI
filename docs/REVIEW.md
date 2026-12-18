# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T1.1–T1.6 — Core library (bundled)
**Round:** 3 (FINAL)
**Verdict:** CHANGES REQUESTED

## Checks run

| Check | Result |
|---|---|
| cargo fmt --all -- --check | PASS |
| cargo clippy --workspace --all-targets -- -D warnings | PASS; zero warnings |
| cargo test --workspace | PASS; 37 unit tests + 6 doc tests |

All required commands ran with `CARGO_NET_OFFLINE=true`; none were blocked by sandbox/network. MarkItDown is installed and its PDF test passed. Reviewed `git diff main...HEAD`, the round-3 fix commit, and the updated handoff. Windows execution was unavailable; the Windows finding below follows from its compiled code path. Optional `git diff --check main...HEAD` reports only whitespace in the generated PDF fixture (nonblocking).

## Acceptance criteria

- [x] T1.1 — public types, defaults and friendly error-display tests.
- [x] T1.2 — fixtures for all nine formats; renamed OOXML detection.
- [x] T1.3 — input size, ZIP expansion and entry guards; bypass and overflow regressions pass.
- [x] T1.4 — all eight native formats produce expected content/structure; direct calls enforce limits.
- [ ] T1.5 — availability, install guidance, argv, optional real conversion and Unix timeout tests pass; Windows timeout cleanup remains defective.
- [x] T1.6 — Auto/Native/Python routing and unavailable-backend guidance tested.

## Round-2 findings verified

| Previous # | Result |
|---|---|
| 1 — descendants/reader threads leak on timeout | PARTIAL. Unix now creates a separate process group and kills it on timeout; the strengthened regression verifies the descendant PID disappears and passes. Windows retains the original direct-child-only cleanup (finding 1). |
| 2 — maximum timeout panics | FIXED. `checked_add` defines an unrepresentable deadline as unlimited; the `timeout_secs = u64::MAX` regression passes without a panic. |

The earlier prefixed-ZIP, direct-backend-limit and maximum-ZIP-limit fixes remain intact and their regressions pass.

## Findings

| # | Severity | File:line | Problem | Suggested fix |
|---|---|---|---|---|
| 1 | BLOCKING | crates/core/src/converter/python.rs:161–172 | Round-2 finding 1 remains on Windows, the primary target in SPEC §2. Process-group creation and termination are Unix-only; Windows calls only `child.kill()`/`wait()`. If a helper inherits stdout/stderr and outlives the direct child, timeout returns while that helper and both detached `read_to_end` threads remain alive, retaining their buffers. The source comment and updated HANDOFF explicitly acknowledge this gap; the cleanup regression is Unix-only. | Provide Windows process-tree cleanup (e.g. a Job Object) and ensure pipe readers terminate after timeout. Add a Windows regression that checks descendant and reader cleanup. |

## Scope check

- Changes remain within the bundled core tasks, supporting synthetic fixtures and documentation; API choices are recorded in ADR-004. Nested-archive limits remain tracked separately as T1.7.
- No `unwrap()`, `expect()`, `panic!`, or `println!` occurs in executable non-test core code. Unix process termination uses a documented `libc::kill` call.
- Python receives the file path as a separate argument and uses a dedicated temporary directory. No document execution, document-supplied path traversal, runtime network calls, telemetry or personal fixture data was found in the reviewed code.
- Tests cover normal conversions, routing, errors, limits and the repaired overflow. Timeout cleanup coverage is meaningful on Unix but absent on Windows.

## Summary

All required offline checks pass. The overflow finding is fixed; timeout cleanup is only partially fixed. One blocking Windows resource leak remains. This is the third and final review round: stop the loop for the human decision required by LOOP.md §Rules. No source files were modified by this review.

## Decision after round 3 (LOOP.md rule 3)
Human delegated full authority to the builder agent for this session. Decision: **accept** T1.1–T1.6.
The only open finding (Windows descendant cleanup on timeout) needs a Win32 Job Object that cannot be
built or tested on the current macOS machine; shipping unverified `unsafe` Win32 code is the bigger risk.
Tracked as **T1.8** to do once Windows CI is running. Unix behaviour is fixed and tested.
