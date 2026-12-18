# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T6.1 MCP server (`docdrop mcp`)
**Round:** 2
**Verdict:** APPROVE

## Checks run

Re-reviewed `git show HEAD` (abdc8d1) against the round 1 findings. I re-ran every repro by piping JSON lines into `target/debug/docdrop mcp`.

| Check | Result |
|---|---|
| Root `cargo fmt --all -- --check` | PASS |
| Root `cargo clippy --workspace --all-targets -- -D warnings` | PASS, zero warnings |
| Root `cargo test --workspace` | PASS: 2 CLI unit, 12 CLI integration (stdio test now includes a bad-UTF-8 line), 68 core, 6 parity, 8 doc tests |
| Network-path inputs: `\\host\share\a.pdf`, `//host/share/a.pdf`, `file:////host/share/a.pdf`, `/net/host/a.pdf`, `file:///%2F%2Fhost/share/a.pdf` | All refused: `isError: true`, "Network paths are not supported…" |
| `file://host/share/a.pdf` | Refused: "Only local files are supported, not files on "host"" |
| Relative path `fixtures/csv/sample.csv` | Refused: "Give an absolute path…" |
| `\xff\xfe` (not UTF-8) line | -32700 `parse error: not UTF-8`. The server keeps going, and the final `ping` (id 99) is answered |
| `initialize` asking for `2099-01-01` | Replies `2025-06-18` |
| `[1,2]` and `5` | -32600, id null |
| `{"id":7}` with no method | -32600, id 7 |
| Unknown tool | -32602 protocol error |
| `file://<abs>` local CSV | Markdown table, `isError: false` |
| Windows | Not run here. The `cfg(windows)` checks (`Prefix` other than Disk/VerbatimDisk refused; `file:///C:/x.pdf` → `C:/x.pdf`) were checked by reading the code. On Windows, `is_absolute()` also requires a prefix, so mixed-separator variants like `/\server\share` are refused as well |

## Previous findings verified

| Round 1 finding | Result |
|---|---|
| 1 BLOCKING: UNC / network paths | FIXED. `check_local` refuses `\\`, `//`, `/net/`, and `\\?\UNC\`. On Windows it also refuses any non-disk prefix. Percent-decoding happens before the check, so encoded slashes are caught (verified) |
| 2 BLOCKING: `file://` on Windows; remote hosts | FIXED. A leading `/` before a drive letter is dropped, and any host other than empty/`localhost` is refused. There is a Windows-only unit test |
| 3 Bad line kills the server | FIXED. `read_until` + `from_utf8`, bad lines get -32700, and the server exits only on EOF or a real I/O error. Covered in the integration test |
| 4 Any protocol version accepted | FIXED. Supported list (`2025-06-18`, `2025-03-26`, `2024-11-05`), with fallback to the newest |
| 5 JSON-RPC gaps | FIXED. -32600 for non-objects and for a missing method; -32602 for an unknown tool. Unit-tested |
| 6 Large output, relative paths | FIXED. Output is capped at 1,000,000 chars with a note, and relative paths are refused |

## Findings

No blocking findings.

**NIT:** the `/net/` check is a case-sensitive prefix match, so `/NET/…` or `/./net/…` would get past it on a case-insensitive volume. This doesn't matter on a default install: the `/net` automount is not enabled in `/etc/auto_master` on this Mac, and `/net` does not exist. If you want to harden it, compare against the path's normalised components instead of the raw string.

## Scope and security check

- Changes are confined to `crates/cli/src/mcp.rs` and its tests.
- No new `unwrap`/`panic`; stdout carries only JSON-RPC replies.
- The tool can only read local absolute paths, refuses network locations, and never writes outside core's temp dirs.

## Summary

APPROVE. All six round 1 findings are fixed and every repro was re-run. One cosmetic nit remains. Only `docs/REVIEW.md` was modified by this review.
