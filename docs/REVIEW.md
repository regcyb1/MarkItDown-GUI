# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T2.1 CLI + T2.2 watch mode + T3.1–T3.3 parity harness
**Round:** 2
**Verdict:** CHANGES REQUESTED

## Checks run

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS; zero warnings |
| `cargo test --workspace` | Environment-blocked watch validation; seven other CLI integration tests passed. |
| `cargo test -p docdrop-core -- --nocapture` | PASS: 41 unit tests, five parity tests, seven doc tests; real MarkItDown PDF test passed. |

All Cargo checks used `CARGO_NET_OFFLINE=true`. The workspace command exited 101 at `watch_converts_new_file`. A separate probe captured `could not watch …: Failed to start watching`; the attempted unsandboxed rerun was rejected with `approval request failed`. This sandbox limitation is not a blocking code finding. Windows execution was unavailable.

Reviewed `git diff main...HEAD`, including round-2 commit `356e67b`, and all requested documentation. Golden regeneration in an isolated temporary copy with MarkItDown 0.1.10 reproduced all nine committed outputs byte for byte.

## Acceptance criteria

| Task | Assessment |
|---|---|
| T2.1 | CLI flags, recursion, summary, failure exit code and input-preservation regressions pass. |
| T2.2 | Recursive watcher, debounce and `.md` exclusion implemented; drop-file acceptance remains environment-blocked. |
| T3.1 | Synthetic fixtures cover requested formats/features, including merged cells and speaker notes. |
| T3.2 | Generator reproduces committed reference outputs. |
| T3.3 | Native defaults score 1.000 and missing coverage is rejected; table-count enforcement remains incomplete (finding 1). |

## Round-1 findings verified

| Previous # | Result |
|---|---|
| 1 — output aliases overwrite input | FIXED. Shared writer checks canonical paths and replaces output directory entries via a temporary file. Symlink, path-alias, hard-link and replacement regressions pass; CLI and watch use it. |
| 2 — missing goldens silently skipped | FIXED. Discovery starts from sources, requires corresponding goldens and coverage for every native-default format. Both negative regressions pass. |
| 3 — ordered lists / tables ignored | PARTIAL. Ordered-item counting is fixed. Table blocks are counted after blank-line removal, so adjacent tables can still collapse undetected (finding 1). |

## Findings

| # | Severity | File:line | Problem | Suggested fix |
|---|---|---|---|---|
| 1 | BLOCKING | crates/core/tests/parity.rs:18,72–77 | `normalize` removes blank lines before `structure` counts contiguous pipe-row blocks. Two tables separated only by a blank line therefore count as one. A probe compiled from the exact helpers compared two tables against one merged table with the second delimiter removed: similarity **0.986**, and both structures reported `tables: 1, table_rows: 4`. The gate accepts loss of a table, contrary to SPEC §4. The new test separates tables with prose, so it misses this case. | Compute structure while retaining Markdown block boundaries; add a regression for two blank-separated tables versus one merged table with the same content rows and similarity ≥ 0.90. |

Reproduction: prepend 30 identical prose lines to each of these Markdown strings and pass them through the existing helpers:

```text
golden: "| A |\n|---|\n| one |\n\n| B |\n|---|\n| two |\n"
native: "| A |\n|---|\n| one |\n| B |\n| two |\n"
```

## Scope check

Implementation changes fit the authorized stacked tasks and review fixes; ADR-005 records routing choices. Four generated Tauri schema files are unrelated incidental additions. No executable non-test core `unwrap()`, `expect()`, or `panic!` was found. Input/ZIP limits, separate-argument Python invocation and timeout handling remain intact. Fixtures are synthetic; no new document execution or runtime networking was introduced. Previously accepted T1.7/T1.8 limitations and deferred output collisions remain separate tasks.

## Summary

Two previous findings are fixed; table counting still needs the blocking correction above. Watch acceptance remains environment-blocked. Only `docs/REVIEW.md` was modified by this review.
