# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T1.1–T1.6 — Core library (bundled)
**Round:** 1
**Verdict:** CHANGES REQUESTED

## Checks run
| Check | Result |
|---|---|
| cargo fmt --all -- --check | PASS |
| cargo clippy --workspace --all-targets -- -D warnings | PASS; zero warnings |
| cargo test --workspace | PASS; 30 unit tests + 6 doc tests |

All required commands ran with `CARGO_NET_OFFLINE=true`; none were blocked by sandbox/network. The installed MarkItDown PDF test passed. Additional public-API probes were compiled outside the repository against the built library; their reproduced failures are below.

## Acceptance criteria
- [x] T1.1 — public types, defaults and friendly error messages have tests.
- [x] T1.2 — fixtures cover all nine formats; renamed OOXML files are tested.
- [ ] T1.3 — isolated size/bomb tests pass, but limits can be bypassed and one valid limit causes a panic (findings 1, 3, 4).
- [x] T1.4 — all eight native fixture formats convert; heading/table/content assertions pass. Direct backend limit enforcement needs correction (finding 3).
- [ ] T1.5 — subprocess arguments, missing-program guidance, optional real conversion and simple timeout tests pass; the timeout does not cover pipe draining (finding 2).
- [x] T1.6 — Auto/Native/Python selection and unavailable-backend guidance are tested. Router security needs correction (finding 1).

## Findings
| # | Severity | File:line | Problem | Suggested fix |
|---|---|---|---|---|
| 1 | BLOCKING | crates/core/src/router.rs:29; crates/core/src/detect.rs:27 | ZIP checks depend on recognizing OOXML at byte zero. Prepending `PREAMBLE` to `fixtures/docx/sample.docx`, keeping hint `docx`, and forcing Python with `max_unzipped_bytes = 1` successfully converts the document with real MarkItDown. The unmodified fixture returns `ZipTooLarge`. Thus a prefixed ZIP bypasses both archive limits. | Validate archives independently of the detected enum before dispatch, including prefixed ZIPs; reject ambiguous inputs if they cannot be safely validated. Add public-API regression tests for byte and entry limits through Python. |
| 2 | BLOCKING | crates/core/src/converter/python.rs:119–135 | Once the direct child exits, the deadline stops being checked and `join` waits indefinitely for pipe EOF. A fake executable containing `sleep 3 &`, `echo converted`, `exit 0` returns success after about 3.34 seconds despite `timeout_secs = 1`. A longer-lived descendant can hang conversion indefinitely. | Enforce the deadline through stdout/stderr collection and clean up readers/processes on timeout. Add a fake-command test where a descendant inherits the pipes after its parent exits. |
| 3 | BLOCKING | crates/core/src/converter/python.rs:63; crates/core/src/converter/native.rs:24 | Public backend methods bypass shared limits: `PythonBackend` using `/usr/bin/true` accepts `b"too big"` with `max_input_bytes = 1`; `NativeBackend` converts the DOCX fixture with `max_zip_entries = 0`. These public APIs accept options without documenting a validation precondition. | Apply shared size/archive validation at every public conversion entry point, or restrict unchecked backend access behind a validated API. Test direct backend calls as well as the router. |
| 4 | BLOCKING | crates/core/src/limits.rs:41 | `max_unzipped_bytes = u64::MAX` makes `limit - total + 1` overflow on the first entry. Converting the normal DOCX fixture panics in a debug build; release arithmetic wraps and skips the first entry's streaming check. | Use overflow-safe budget arithmetic and test the maximum limit with a nonempty archive. |

## Scope check
- Changes fit the explicitly bundled core tasks. Synthetic fixtures and their generator support T1 acceptance; no unrelated application work was added. API refinements are recorded in ADR-004 and HANDOFF.md is updated.
- No explicit `unwrap()`, `expect()`, `panic!`, or `println!` occurs in executable non-test core code; occurrences are tests/doc examples. Finding 4 is an implicit arithmetic panic.
- Native conversion uses bytes without a network describer; Python receives a separate path argument and uses an automatically cleaned dedicated temporary directory. No document execution, external file traversal, telemetry or personal fixture data was found.
- Existing tests cover normal conversions and routing well, but isolated guard tests miss dispatch bypasses, direct backend calls, maximum-limit arithmetic and inherited subprocess pipes. Add regressions for the reproduced findings.

## Summary
All required offline checks pass. Four reproduced correctness/security defects require changes before approval.
