# Handoff (Builder → Reviewer)

> Builder fills this in at the end of each round. Reset to this template after the task is merged.

**Task:** T1.1–T1.6 — Core library (bundled phase; human gave full authority + asked for efficiency)
**Branch:** task/T1-core
**Round:** 2

## What I changed
- T1.1 `types.rs` (Format, BackendChoice, ConvertOptions + defaults, ConvertResult), `error.rs` (thiserror, user-friendly messages).
- T1.2 `detect.rs`: magic bytes (PDF, ZIP, OLE) → ZIP part names (word/ppt/xl) → extension → text sniff. Content beats extension.
- T1.3 `limits.rs`: `check_size`, `check_zip` (entry count, declared size, then streaming decompress with cap).
- T1.4 `converter/native.rs`: thin `anytomd` wrapper.
- T1.5 `converter/python.rs`: `markitdown <tmpfile>` via `Command` (no shell), dedicated tempdir auto-deleted,
  pipes drained on threads, poll-based timeout + kill, PATH lookup (Windows: .exe/.cmd/.bat), friendly install hint.
- T1.6 `router.rs` + `lib.rs`: `convert_file` (size checked from metadata before read), `convert_bytes`, `python_backend_available`.
- `scripts/make_fixtures.py` (uv script) + synthetic fixtures for all 9 formats (needed by T1.2/T1.4; T3.1 will extend).

## How to test it
```bash
cargo test --workspace
```
Real MarkItDown test runs only if `markitdown` is on PATH (installed locally via `uv tool install 'markitdown[all]'`); otherwise it skips.
Fake-markitdown tests (timeout, argv, stderr) are `cfg(unix)`.

## Checks
- [x] cargo fmt
- [x] cargo clippy -D warnings
- [x] cargo test (36 tests)

## Decisions / assumptions
- See ADR-004 in DECISIONS.md (ext_hint on trait, extra zip limits, public Router, anytomd features).
- Auto + format native can't do + python missing → `UnsupportedFormat` with install hint (not `BackendUnavailable`, since user didn't ask for python).
- OLE files are Xls only with `.xls` ext or a Workbook/Book stream; `.doc`/`.ppt` → Unknown (python).

## Known gaps / follow-up tasks added to TASKS.md
- Timeout/argv tests are unix-only (Windows CI covers missing-program path only).
- Added T1.7: nested archives (zip inside zip) are only bounded by the outer limits; MarkItDown's ZIP converter recurses.
