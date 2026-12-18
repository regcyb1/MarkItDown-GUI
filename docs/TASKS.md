# Task Board

Status: `[ ]` todo · `[~]` in progress · `[r]` in review · `[x]` done
One task per loop. Agents: add new tasks at the bottom of the right phase; never silently expand a task.

---

## Phase 0 — Repo setup

- [x] **T0.1 Workspace skeleton**
  Cargo workspace with `crates/core` (lib) and `crates/cli` (bin). `.gitignore`, `rust-toolchain.toml` (stable), `rustfmt.toml`.
  *Accept:* `cargo build`, `cargo test`, `cargo clippy -D warnings` pass on an empty project.

- [x] **T0.2 License & notice**
  `LICENSE` (MIT, owner's name), `NOTICE` with Microsoft MarkItDown MIT attribution, README with name, purpose, "powered by Microsoft's open-source MarkItDown", no Microsoft branding.
  *Accept:* files exist; README renders on GitHub.

- [r] **T0.3 CI**
  GitHub Actions: fmt check, clippy, test on Windows + Ubuntu. Dependabot for cargo (+ npm later).
  *Accept:* workflow green on a PR. *(Blocked: needs GitHub remote; human to push.)*

## Phase 1 — Core library

- [x] **T1.1 Types & errors** — `Format`, `BackendChoice`, `ConvertOptions` (with defaults), `ConvertResult`, `ConvertError` (thiserror).
  *Accept:* unit tests for defaults and error display messages.

- [x] **T1.2 Format detection** — `detect_format(bytes, ext_hint)` using magic bytes + extension; distinguish DOCX/PPTX/XLSX by ZIP contents.
  *Accept:* tests with a fixture of each type, plus a renamed file (e.g. `.docx` that is really `.xlsx`).

- [x] **T1.3 Limits** — enforce `max_input_bytes`; zip-bomb guard (max total uncompressed size, max entries).
  *Accept:* tests that oversized input and a crafted zip bomb return the right errors without crashing.

- [x] **T1.4 Native backend** — wrap `anytomd`; implement `Converter` for its supported formats.
  *Accept:* converts each fixture; output non-empty; headings/tables present where expected.

- [x] **T1.5 Python backend** — subprocess `markitdown <path>`, no shell, timeout, availability check, friendly error when missing.
  *Accept:* tests skip cleanly (not fail) when `markitdown` isn't installed; timeout test with a fake slow command.

- [x] **T1.6 Router + public API** — `convert_file`, `convert_bytes`; Auto picks native when supported else python.
  *Accept:* tests for each `BackendChoice` path including "python unavailable" fallback message.

- [ ] **T1.7 Nested archive guard** — MarkItDown recursively converts ZIPs; an inner archive's expansion is not bounded by our outer check. Recurse the zip check into entries that are themselves ZIPs (depth/size cap) or refuse nested archives on the python path.

- [ ] **T1.8 Windows process-tree kill** — on timeout, Windows kills only the direct `markitdown` child; a helper that inherited the pipes survives. Assign the child to a Job Object (`KILL_ON_JOB_CLOSE`), terminate the job on timeout; add a Windows CI regression (Codex T1 round 3).

## Phase 2 — CLI

- [x] **T2.1 CLI** — `docdrop <file|folder>... [-o DIR] [--backend auto|native|python] [--stdout]`; recursive folders; summary at end (converted / failed).
  *Accept:* integration tests with `assert_cmd`; exit code 1 if any file failed.

- [x] **T2.2 Watch mode** — `docdrop watch <dir>` using `notify`; converts new/changed supported files, ignores its own `.md` outputs, debounces.
  *Accept:* test drops a file into a temp dir and sees the `.md` appear.

- [ ] **T2.3 Output name collisions** — `a.docx` + `a.pdf` both map to `a.md`; detect and pick a unique name (e.g. `a.pdf.md`) instead of overwriting.

## Phase 3 — Parity harness

- [x] **T3.1 Fixtures** — small synthetic DOCX/PPTX/XLSX/CSV/HTML/PDF samples (headings, lists, tables, links, merged cells, speaker notes). No real data.
- [x] **T3.2 Golden generator** — `scripts/make_golden.sh` runs Python MarkItDown over fixtures → `fixtures/golden/*.md`.
- [x] **T3.3 Parity tests** — similarity score + structure checks per SPEC §4; prints a table of scores; fails below threshold only for formats marked "native default".

- [ ] **T3.4 DOCX list parity** — native drops bullets for `List Bullet` style paragraphs (style-level numbering). Fix upstream in `anytomd` or post-process; goal DOCX ≥ 0.90.
- [ ] **T3.5 JSON parity** — native wraps JSON in a code fence and sorts keys; decide which output we want, then align.

## Phase 4 — Desktop app (Tauri 2)

- [r] **T4.1 Tauri scaffold** in `app/`, calling `docdrop-core` via Tauri commands.
- [r] **T4.2 Drop zone + queue** — files and folders, per-file status, converts in background threads, UI never freezes.
- [r] **T4.3 Preview pane** — rendered/raw toggle, copy, save, save all.
- [r] **T4.4 Settings** — output folder, backend choice, watch folder; persisted.
- [r] **T4.5 Python-missing banner** with install instructions.
- [ ] **T4.6 Polish** — keyboard shortcuts, accessibility, error messages reviewed by a non-programmer.

- [ ] **T4.7 App CI** — build + test `app/src-tauri` in CI (needs webkit2gtk on Ubuntu; Windows runner fine).

## Phase 5 — Release

- [ ] **T5.1 Windows installer** via `tauri build`; GitHub Release workflow on tag `v*`.
- [ ] **T5.2 User guide** in README with screenshots.
- [ ] **T5.3 Changelog** (`CHANGELOG.md`, Keep a Changelog style).

## Phase 6 — Later

- [ ] **T6.1 MCP server mode** (`docdrop mcp`) exposing `convert_to_markdown(uri)` via `rmcp`, stdio transport.
- [ ] **T6.2 Evaluate native PDF** crates against golden outputs; decide in DECISIONS.md.
- [ ] **T6.3 macOS / Linux builds.**
