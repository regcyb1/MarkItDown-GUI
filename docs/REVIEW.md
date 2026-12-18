# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T4.1–T4.5 desktop app
**Round:** 2
**Verdict:** APPROVE

## Checks run

All Cargo commands used `CARGO_NET_OFFLINE=true`. Read AGENTS.md, SPEC, LOOP, TASKS and HANDOFF (including “T4 — Round 2 replies”); reviewed `git diff main...HEAD` and the round-2 changes.

| Check | Result |
|---|---|
| Root `cargo fmt --all -- --check` | PASS |
| Root `cargo clippy --workspace --all-targets -- -D warnings` | PASS; zero warnings |
| Root `cargo test --workspace` | Watch validation environment-blocked; seven other CLI tests passed |
| Root `cargo test --workspace -- --skip watch_converts_new_file` | PASS: seven CLI, 41 core unit, six parity and eight doc tests |
| App `cargo fmt --all -- --check` | PASS |
| App `cargo test` | Six tests passed; watcher regression environment-blocked |
| App `cargo clippy --all-targets -- -D warnings` | PASS; zero warnings |
| `cd app && npm test` | PASS: one test |
| `node --check` for both UI scripts | PASS |
| Original UI scripts with mocked DOM/IPC | PASS: Clear, failed selection and out-of-order successful preview responses |
| `cd app && npm run tauri build -- --debug` | Unavailable: local Tauri CLI absent (`tauri: command not found`) |

App Cargo commands initially hit an enclosing-workspace conflict caused by this checkout's nested location. They were rerun against an unchanged `git archive HEAD` copy under `/tmp`, where compilation and Clippy succeeded.

Both full test suites exited 101 on watcher validation: the app regression failed while starting its initial valid watcher with “Failed to start watching”; the CLI watcher produced no output file. This matches the previously documented macOS sandbox limitation. The outside-sandbox retry was rejected with `approval request failed`. These are environment-blocked checks, not blocking code findings. Desktop interaction, packaging and Windows execution remain unverified here.

## Acceptance criteria

| Task | Assessment |
|---|---|
| T4.1 | Tauri scaffold and core command integration implemented; app compiles |
| T4.2 | File/folder queue and statuses implemented; conversion, traversal, rendering and saves use worker threads |
| T4.3 | Rendered/raw preview, copy, save and save-all implemented; stale-response probes pass |
| T4.4 | Persisted output/backend/watch settings implemented; failed replacement now releases the previous watcher by inspection |
| T4.5 | Availability check and missing-Python banner/install instructions implemented |

## Previous findings verified

| Round-1 finding | Result |
|---|---|
| 1 — Synchronous traversal/render/save block the window | FIXED. All three commands are async and delegate to `off_ui`/`spawn_blocking`; worker-thread regression passes |
| 2 — Pending preview restores the wrong document | FIXED. Every preview update advances the token, including Clear and failed selection; original-handler probes verify stale results are ignored |
| 3 — Failed watch replacement retains the old watcher | FIXED by inspection. `replace` clears the stored watcher before attempting creation, leaving `None` on failure; executable regression is environment-blocked above |
| Suggestion — Settings ignore `hidden` | FIXED. Explicit `[hidden] { display: none !important; }` overrides the settings flex rule |

## Findings

No blocking findings.

**SUGGESTION — Exercise the real preview handler in the committed UI test.** `app/tests/latest.test.js` tests the guard through a substitute render function; it would still pass if `renderPreview` stopped using the guard. Add mocked-DOM/IPC coverage of the actual handler for Clear and failed selection, as verified during this review.

## Scope and security check

Changes fit T4.1–T4.5 and their review fixes; ADR-006 records the app architecture. Core/CLI changes only share the folder-extension filter. No executable non-test core `unwrap()`, `expect()` or `panic!` was found. Existing input/ZIP limits, separate-argument Python invocation, timeout handling, temporary-file cleanup and protected output writes remain intact.

Document text/errors use text nodes or textarea values; preview raw HTML is escaped. CSP restricts scripts, images and connections; capabilities are limited to the local main window and file/folder picker. No new runtime networking or document execution was introduced. Link-scheme filtering/navigation guarding remains optional hardening. Previously tracked archive, Windows process-tree and output-collision follow-ups remain separate tasks.

## Summary

APPROVE: all three round-1 blockers and the visibility suggestion are addressed, with validation limits recorded above. Only `docs/REVIEW.md` was modified by this review.
