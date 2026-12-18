# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T4.1–T4.5 desktop app
**Round:** 1
**Verdict:** CHANGES REQUESTED

## Checks run

All Cargo commands used `CARGO_NET_OFFLINE=true`.

| Check | Result |
|---|---|
| Root `cargo fmt --all -- --check` | PASS |
| Root `cargo clippy --workspace --all-targets -- -D warnings` | PASS; zero warnings |
| Root `cargo test --workspace` | Environment-blocked watch validation; seven other CLI integration tests passed |
| `cargo test -p docdrop-core` | PASS: 41 unit tests, six parity tests, eight doc tests |
| App `cargo fmt --all -- --check` | PASS |
| App `cargo test` | PASS: five tests |
| App `cargo clippy --all-targets -- -D warnings` | PASS; zero warnings |
| `node --check app/ui/main.js` | PASS |
| UI probes using original JS with mocked DOM/IPC | Confirmed stale preview and missing watch-error cleanup |
| `cd app && npm run tauri build -- --debug` | Unavailable: local Tauri CLI/node_modules absent (`tauri: command not found`) |

The workspace test exited 101 because `watch_converts_new_file` produced no output. A separate watcher probe exited with `Failed to start watching.` The outside-sandbox retry was rejected with `approval request failed`. This matches the prior review's environment limitation and is not a blocking code finding. Full desktop interaction, packaging and Windows execution were not verified here.

Read the requested documents, including the final T4 handoff, and reviewed `git diff main...HEAD`.

## Acceptance criteria

| Task | Assessment |
|---|---|
| T4.1 | Scaffold and core command integration implemented; app tests/Clippy pass |
| T4.2 | Background conversion implemented; responsiveness criterion blocked by finding 1 |
| T4.3 | Rendered/raw, copy and save controls implemented; preview correctness blocked by finding 2 |
| T4.4 | Persisted settings implemented; watch-state correctness blocked by finding 3 |
| T4.5 | Availability check and missing-Python banner/install instructions implemented |

## Findings

1. **BLOCKING — Folder expansion, preview rendering and saves block the window.** `app/src-tauri/src/commands.rs:51`, `:81`, `:95`: these are synchronous Tauri commands. Recursive directory traversal, Markdown parsing and filesystem writes execute inline in the IPC handler, unlike `convert`, which uses `spawn_blocking`. Adding a large/slow folder or previewing/saving a large document can stall the desktop event loop, violating T4.2. Move this work to worker threads and add a responsiveness regression check.

2. **BLOCKING — A pending preview restores the wrong document after selection changes or Clear.** `app/ui/main.js:149–166`: `renderPreview` updates metadata/raw text before awaiting IPC, then writes the returned HTML without checking whether the selection changed. Reproduction with delayed IPC: start rendering A, Clear, resolve A → empty metadata/raw but rendered `<h1>A</h1>`. Selecting failed B instead leaves B's metadata above A's rendered content. Invalidate pending renders on every preview update and apply a response only if it is still current; add regressions for both cases.

3. **BLOCKING — Failed watch-folder replacement leaves an active watcher behind an unchecked toggle.** `app/src-tauri/src/watch.rs:24–44` and `app/ui/main.js:193–205`: with A already watched, switching to unavailable/deleted B returns before replacing A's watcher. `applyWatch` then persists `watchOn = false` without stopping A. Its events still trigger conversion and automatic saves through the unconditional listener at line 293. Stop the retained watcher on failure, or preserve and accurately display the previous active configuration. Add a regression covering failed replacement and subsequent events.

**SUGGESTION — Settings visibility:** `app/ui/style.css:21` sets `.settings { display: flex; }`, overriding the browser's default `[hidden]` styling. The panel remains visible when its `hidden` property is true. Add an explicit hidden rule; this can accompany T4.6 polish.

## Scope and security check

Changes fit T4.1–T4.5; ADR-006 records the separate workspace and UI choices. The five app tests cover helper behavior but omit UI state transitions, watcher replacement and responsiveness; add regression coverage with the fixes above.

No confirmed XSS/injection finding: document names, errors and warnings use `textContent`; raw Markdown uses textarea `value`; Rust escapes raw HTML before the preview's `innerHTML` assignment. CSP restricts scripts to self, images to self/data and connections to IPC. Capabilities target only the local main window and grant core APIs plus the open dialog, with no shell/filesystem plugin permissions or remote origins. Markdown link destinations remain in the HTML; scheme filtering and a Rust navigation guard would strengthen the current click-only prevention.

Core changes only extract the shared extension filter. No executable non-test core `unwrap()`, `expect()` or `panic!` was found. Existing input/ZIP limits, separate-argument Python invocation, timeout handling and temporary-file cleanup remain intact. Previously tracked archive/process-tree/output-collision follow-ups remain separate tasks.

## Summary

Resolve the three blocking findings before approval. Only `docs/REVIEW.md` was modified by this review.
