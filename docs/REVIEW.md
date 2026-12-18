# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T2.1 CLI + T2.2 watch mode + T3.1–T3.3 parity harness
**Round:** 3 (FINAL)
**Verdict:** APPROVE

## Checks run

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS; zero warnings |
| `cargo test --workspace` | Environment-blocked watch validation; seven other CLI integration tests passed. |
| `cargo test -p docdrop-core -- --nocapture` | PASS: 41 unit tests, six parity tests, seven doc tests; real MarkItDown PDF test passed. |

All Cargo commands used `CARGO_NET_OFFLINE=true`. The workspace command exited 101 because `watch_converts_new_file` produced no output file. A separate probe captured the watcher exiting with `could not watch …: Failed to start watching.` The outside-sandbox retry was rejected with `approval request failed`. This environment limitation is not a blocking code finding; watch acceptance remains unverified here. Windows execution was unavailable.

Reviewed `git diff main...HEAD`, including round-3 commit `627a203`, and the requested documentation. Fresh MarkItDown 0.1.10 conversions matched all nine committed goldens byte for byte without changing fixtures.

## Acceptance criteria

| Task | Assessment |
|---|---|
| T2.1 | CLI flags, recursion, summary, failure exit code and input-preservation regressions pass. |
| T2.2 | Recursive notify watcher, debounce and `.md` exclusion implemented; drop-file integration test exists but is environment-blocked here. |
| T3.1 | Synthetic fixtures cover requested formats/features, including merged cells and speaker notes. |
| T3.2 | Generator invokes MarkItDown over fixtures; all nine reference outputs reproduced. |
| T3.3 | Score table and structure gate pass. Native defaults CSV/HTML/TXT score 1.000; missing goldens and missing default-format coverage are rejected. |

## Previous findings verified

| Finding | Result |
|---|---|
| Round 2 — blank-separated tables counted as one | FIXED. Similarity still drops blank lines, while structure uses `lines_with_blanks`. The exact reproduction now reports two golden tables versus one native table despite similarity ≥ 0.90. The new regression passes. |
| Round 1 — output aliases overwrite input | FIXED. Canonical-path checks and temporary-file replacement remain intact; alias, symlink, hard-link and replacement regressions pass. CLI and watch share the writer. |
| Round 1 — missing goldens silently skipped | FIXED. Source-driven discovery requires matching goldens and native-default coverage; negative regressions pass. |
| Round 1 — ordered lists / tables ignored | FIXED. Ordered-item and table-block checks pass, including the round-3 boundary regression. |

## Findings

No blocking findings.

## Scope check

Changes fit the authorized stacked tasks and review fixes; ADR-005 records routing choices. Four generated Tauri schema files remain incidental additions outside these tasks, a nonblocking scope concern. No executable non-test core `unwrap()`, `expect()` or `panic!` was found. Input/ZIP limits, separate-argument Python invocation, timeout handling and temporary-file cleanup remain intact. Fixtures are synthetic; no new document execution, document-supplied path traversal or runtime networking was introduced. Previously accepted T1.7/T1.8 limitations and deferred output collisions remain separate tasks.

## Summary

The round-2 blocker is fixed and its regression passes. APPROVE with the watch validation limitation above. Only `docs/REVIEW.md` was modified by this review.
