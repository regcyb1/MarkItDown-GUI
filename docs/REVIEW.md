# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T2.1 CLI + T2.2 watch mode + T3.1–T3.3 parity harness
**Round:** 1
**Verdict:** CHANGES REQUESTED

## Checks run

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS; zero warnings |
| `cargo test --workspace` | BLOCKED for watch validation: macOS watcher cannot start in sandbox. Six other CLI tests passed. |
| `cargo test -p docdrop-core -- --nocapture` | PASS: 37 unit tests, 2 parity tests, 6 doc tests; real MarkItDown PDF test passed. |

All Cargo checks used `CARGO_NET_OFFLINE=true`. The workspace run exited 101 because `watch_converts_new_file` found no output. Separate probes in both temporary-directory locations revealed `could not watch …: Failed to start watching`; the attempted unsandboxed rerun was rejected (`approval request failed`). This environment limitation is not a blocking code finding. Windows execution was unavailable.

Reviewed `git diff main...HEAD` (commits `4cb9ba8`, `6a638c5`, `f1d0a95`) and all requested documentation. Golden regeneration in an isolated temporary copy succeeded with MarkItDown 0.1.10; all nine outputs matched the committed goldens byte for byte.

## Acceptance criteria

| Task | Assessment |
|---|---|
| T2.1 | CLI flags, recursive output, summary, `assert_cmd` tests and mixed conversion-failure exit code implemented; input safety needs finding 1 fixed. |
| T2.2 | Recursive watcher, debounce and `.md` exclusion implemented; drop-file acceptance test remains environment-blocked. |
| T3.1 | Synthetic fixtures cover the requested formats and features, including merged cells and speaker notes. |
| T3.2 | Generator works and reproduces committed reference outputs. |
| T3.3 | Current native defaults score 1.000; enforcement is incomplete (findings 2–3). Auto routing follows ADR-005; DOCX → Python verified. |

## Findings

| # | Severity | File:line | Problem | Suggested fix |
|---|---|---|---|---|
| 1 | BLOCKING | crates/cli/src/main.rs:163–170 | The overwrite guard compares path spellings; `fs::write` follows output symlinks. Reproduced in a temp directory: create `notes.csv`, symlink `notes.md` to it, then convert `notes.csv --backend native`. Exit is 0, but the CSV input is replaced by Markdown. The shared writer exposes watch mode too. This is input destruction, separate from the deferred same-stem output collision task T2.3. | Prevent writing through output aliases to inputs, including symlinks/hardlinks, or replace outputs safely without modifying linked targets. Add input-preservation regressions. |
| 2 | BLOCKING | crates/core/tests/parity.rs:73–80 | Discovery starts from goldens, so fixtures without a golden are silently untested. Compiling the unchanged harness against a temporary fixture tree with the entire HTML golden directory absent still passed. HTML remains a native default without any parity check, violating SPEC §4's every-fixture gate. | Enumerate source fixtures, require a corresponding golden, and require coverage for every native-default format. Test missing-golden rejection. |
| 3 | BLOCKING | crates/core/tests/parity.rs:60–65 | Structure checks count only unordered list items and table rows, whereas SPEC §4 requires list items and tables. A probe using these exact helpers compared 20 identical prose lines against the same text plus `1. Lost item`: similarity was 0.976 and both structures reported zero lists, so losing the ordered item passes the gate. Table count is never checked either. | Count ordered and unordered list items and actual tables; retain row checks if useful. Add regressions where structure differs despite similarity ≥ 0.90. |

## Scope check

Changes fit the authorized stacked tasks; ADR-005 records the routing change. No executable non-test core `unwrap()`, `expect()`, or `panic!` was found. Existing size/ZIP guards and separate-argument, timed Python subprocess handling remain intact. Fixtures are synthetic. Previously accepted T1.7/T1.8 limitations are tracked separately and are not reopened here.

## Summary

Fix the three blocking findings and rerun the checks. Watch acceptance still needs an environment that can start filesystem monitoring. Only `docs/REVIEW.md` was modified by this review.
