# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T7.5 More native formats
**Round:** 5
**Verdict:** APPROVE

## Checks run

Read AGENTS.md, SPEC, LOOP, TASKS and HANDOFF, including T7.5 rounds 2–5. Reviewed `git diff main...HEAD` through `8c3fa18`. All Cargo commands used `CARGO_NET_OFFLINE=true`.

| Check | Result |
|---|---|
| Root `cargo fmt --all -- --check` | PASS |
| Root `cargo clippy --workspace --all-targets -- -D warnings` | PASS, zero warnings |
| Root `cargo test --workspace` | Incomplete: 9 CLI tests passed; 2 watcher tests could not start a macOS filesystem watcher |
| Supplemental `cargo test -p docdrop-core` | PASS: 80 unit, 6 parity, 8 doc tests |
| App `cargo test` | 6 passed; 1 watcher test blocked by the same watcher-startup limitation |
| App `cargo clippy --all-targets -- -D warnings` | PASS, zero warnings |
| App `npm test` | PASS: 1 test |
| CLI RDF conversion probes | PASS: generic RDF/XML preserved verbatim; default-namespace and prefixed RSS 1.0 retained feed title, item title and body |

App Cargo checks ran against an unchanged temporary source copy because the nested worktree selected the enclosing checkout's workspace. Existing OCR model files from the primary checkout supplied the missing git-ignored resources; no download was needed.

A direct CLI watcher probe also exited with `Failed to start watching`. Watcher runtime code is unchanged by this task. An outside-sandbox retry was unavailable (`approval request failed`); these environment limitations are not treated as task failures.

## Previous findings verified

| Finding | Result |
|---|---|
| Round 5: generic RDF/XML treated as RSS | FIXED. Generic RDF now routes to XML and retains its content in a fence. RSS 1.0 still routes to RSS when its namespace is declared. Verified detector regression tests and all three CLI probes above. |
| Rounds 2–4 fixes | Regression tests passed for bounded XML/code fencing, EPUB deduplication, structural detection, Atom XHTML/text types, MSG truncation/codepages/HTML decoding, feed scaling and XML/feed encoding. No fixed finding re-raised. |

## Findings

No new blocking findings.

## Scope and security check

The requested native formats are implemented and tested. Input and ZIP expansion limits remain enforced; archive entries stay in memory, EPUB references resolve inside the archive, and MSG attachments are listed only. No new document execution, external entity fetching, or non-test core `unwrap()` / `expect()` / `panic!` calls found.

## Summary

APPROVE. Round-5 RDF fix verified; watcher coverage remains limited by this environment. Only `docs/REVIEW.md` was modified by this review.
