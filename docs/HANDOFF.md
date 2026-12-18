# Handoff (Builder → Reviewer)

> Builder fills this in at the end of each round. Reset to this template after the task is merged.

**Task:** T1.1–T1.6 — Core library (bundled phase; human gave full authority + asked for efficiency)
**Branch:** task/T1-core
**Round:** 3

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

## Replies to review findings (round 2+)
| Finding | Action |
|---|---|
| R1-1 prefixed ZIP bypass | Fixed. `limits::validate` runs archive checks on anything `ZipArchive` can open (any offset), not only detected OOXML. Tests: `limits::prefixed_zip_still_checked`, `router::prefixed_docx_through_python_is_still_zip_checked`. |
| R1-2 timeout vs pipe drain | Fixed. Readers send over channels; `recv_timeout` uses the same deadline. Test: `timeout_kills_descendant_holding_pipes`. |
| R1-3 backends bypass limits | Fixed. Both backends call `limits::validate` first; router no longer duplicates it. Tests: `native::direct_call_enforces_zip_limits`, `python::direct_call_enforces_limits`. |
| R1-4 overflow at u64::MAX | Fixed with saturating arithmetic. Test: `max_limit_does_not_overflow`. |
| R2-1 descendants/reader threads leak on timeout | Fixed on Unix: child spawned with `process_group(0)`; timeout SIGKILLs the whole group (`libc::kill(-pid)`), so pipes close and reader threads end. Test asserts the descendant PID is gone (verified it fails without the group kill). Windows: direct child only, documented `shortcut:` (needs Job Object). New dep: `libc` (unix only, already transitive). |
| R2-2 `Instant + u64::MAX` panic | Fixed: `checked_add`; `None` = no deadline (`recv_timeout(Duration::MAX)` falls back to blocking `recv`). Test: `max_timeout_does_not_overflow`. |

## Known gaps / follow-up tasks added to TASKS.md
- Timeout/argv tests are unix-only (Windows CI covers missing-program path only).
- Added T1.7: nested archives (zip inside zip) are only bounded by the outer limits; MarkItDown's ZIP converter recurses.

---

**Task:** T2.1 — CLI   **Branch:** task/T2.1-cli (stacked on task/T1-core)   **Round:** 1

## What I changed
- `crates/cli/src/main.rs`: clap derive; `docdrop <file|folder>... [-o DIR] [--backend auto|native|python] [--stdout]`.
  Folders walked recursively (walkdir, no symlink follow, sorted); only known extensions picked up from folders,
  `.md` excluded. Explicit files always tried. Output: `<stem>.md` next to source, or mirrored tree under `-o`.
  Per-file `ok`/`FAIL` lines + `Converted N, failed M.` on stderr; exit 1 if any failed. Refuses to overwrite an input.
- `crates/cli/tests/cli.rs`: 6 `assert_cmd` integration tests.

## Checks
- [x] fmt  - [x] clippy -D warnings  - [x] test (42 total)

## Decisions / assumptions
- New deps: `clap`, `anyhow`, `walkdir` (cli only). `--stdout` conflicts with `-o`.
- Two inputs with the same stem (a.docx + a.pdf) write the same `a.md`; last wins. Logged as follow-up T2.3.

---

**Task:** T2.2 — Watch mode   **Branch:** task/T2.2-watch (stacked on task/T2.1-cli)   **Round:** 1

## What I changed
- `docdrop watch <dir> [-o DIR] [--backend ...]` subcommand (`crates/cli/src/watch.rs`), `notify-debouncer-mini` 0.8
  (500 ms debounce, recursive). Converts new/changed files with folder extensions; `.md` never picked up, so own outputs are ignored.
  Existing files at start are not converted (only new/changed). Errors per file are printed, watcher keeps running.
- Shared `write_markdown` helper extracted in `main.rs` (used by convert + watch).
- Test `watch_converts_new_file`: spawns watcher, drops CSV, waits for `.md` (≤15 s), checks no `.md.md`.

## Checks
- [x] fmt  - [x] clippy -D warnings  - [x] test (49 total)

## Decisions / assumptions
- New dep: `notify-debouncer-mini` (cli only; re-exports `notify`).
- A file literally named `watch` must be passed as `./watch` (clap subcommand wins).

---

**Task:** T3.1–T3.3 — Parity harness   **Branch:** task/T3-parity (stacked on task/T2.2-watch)   **Round:** 1

## What I changed
- T3.1 `scripts/make_fixtures.py` gains an XLSX sheet with a merged header cell (fixtures already cover headings,
  lists, tables, links, speaker notes; all synthetic). Other binaries left untouched (regen only changes timestamps).
- T3.2 `scripts/make_golden.sh` → `fixtures/golden/<format>/<name>.md` via `markitdown` (0.1.10).
- T3.3 `crates/core/tests/parity.rs`: normalised line LCS ratio (difflib-style) + heading/table-row/list counts;
  prints a table; fails only for `Format::native_default()` formats below 0.90 or with structure mismatch.
- Router: Auto now uses native only for `native_default()` formats (CSV/HTML/TXT), else python if available,
  else native. See ADR-005 (score table). Router + lib tests updated.

## Checks
- [x] fmt  - [x] clippy -D warnings  - [x] test

## Decisions / assumptions
- Normalisation also unifies `*`/`-` bullets and table separator rows (Markdown-equivalent syntax).
- This changes T1.6 Auto behaviour (was: native whenever supported). Justified by AGENTS.md "formats move
  to native only when parity tests pass".

## Known gaps
- T3.4 (DOCX bullets) and T3.5 (JSON fence/key order) added.

---

**T2.1 / T2.2 / T3 — Round 2 replies** (Codex review of the stack)

| Finding | Action |
|---|---|
| 1 symlink/alias output overwrites input | Fixed. New `docdrop_core::write_output(source, dest, md)`: refuses when `dest == source` or both canonicalize to the same file (symlinks, `./` spellings → `ConvertError::WouldOverwriteInput`); otherwise writes a temp file in the same folder and renames over `dest`, so a hard link at `dest` is replaced, never written through. CLI + watch use it (app will too). Tests: `output::*` (symlink, alias, hard link, replace), CLI `symlinked_output_never_overwrites_input`. |
| 2 fixtures without goldens silently skipped | Fixed. `collect_cases` starts from source fixtures; a missing golden is an error; every `native_default()` format must have ≥1 fixture. Tests: `missing_golden_is_an_error`, `native_default_format_without_fixture_is_an_error`. |
| 3 structure ignores ordered lists / tables | Fixed. List items count `-` and `1.`/`1)`; `tables` counts table blocks (row counts kept). Test: `structure_catches_lost_ordered_item_and_table` (similarity ≥ 0.90 yet structure differs). |
| T2.2 watch test env-blocked in reviewer sandbox | Passes locally on macOS (FSEvents); CI will run it on Linux/Windows. |

**T3 — Round 3 reply**

| Finding | Action |
|---|---|
| R2-1 blank-separated tables counted as one | Fixed. Similarity still uses `normalize` (blanks dropped); structure now uses `lines_with_blanks`, so a blank line ends a table block. Test: `structure_catches_tables_merged_across_blank_line` (Codex's exact repro, similarity ≥ 0.90, tables 2 vs 1). Parity scores unchanged. |

---

**Task:** T4.1–T4.5 — Desktop app   **Branch:** task/T4-app (stacked on task/T3-parity)   **Round:** 1

## What I changed
- `app/` Tauri 2 app (ADR-006). Commands in `app/src-tauri/src/commands.rs`: `convert` (spawn_blocking),
  `expand_paths` (recursive, supported extensions), `python_available`, `render_markdown` (raw HTML escaped),
  `save_markdown` (uses `write_output`). `watch.rs`: `start_watch` / `stop_watch`.
- `app/ui`: drop zone + Add files / Add folder, queue with per-file status / backend / warnings,
  2 conversions at a time, Convert all (retries failed), Save / Save all / Clear, Rendered/Raw preview, Copy
  (also Ctrl/Cmd+C when nothing is selected), settings panel (output folder, backend, watch folder; persisted),
  MarkItDown-missing banner. Dark mode, visible focus, keyboard-selectable queue items.
- Core: `FOLDER_EXTENSIONS` + `has_folder_extension` moved into core (CLI + app share them).

## How to test it
```bash
cd app/src-tauri && cargo test && cargo clippy --all-targets -- -D warnings
cd app && npm install && npm run tauri build -- --debug --bundles app
```
Manual: opened the built `.app`; a real PDF dropped in converted (PDF via python), Raw preview showed it.

## Checks
- [x] root fmt / clippy / test  - [x] app fmt / clippy / test (5 tests)  - [x] `tauri build --debug` (.app)

## Known gaps
- DMG bundling failed here (Finder AppleScript timeout in this environment); `.app` bundles fine.
- Ctrl+V paste-a-path not done (T4.6). App not in CI yet (T4.7 added).

**T4 — Round 2 replies**

| Finding | Action |
|---|---|
| 1 sync commands block the window | Fixed. `expand_paths`, `render_markdown`, `save_markdown` are now async and run on `spawn_blocking` via `off_ui`. Test `commands_run_off_the_calling_thread`. |
| 2 stale preview paints wrong document | Fixed. `ui/latest.js` guard: each `renderPreview` takes a token; HTML is applied only if still current. Node test `app/tests/latest.test.js` (`npm test`) reproduces render A → Clear → A resolves. |
| 3 failed watch switch leaves old watcher | Fixed. `replace()` drops the old watcher before creating the new one; failure leaves none, matching the UI's "off". Test `failed_switch_stops_previous_watcher`. |
| S settings `[hidden]` overridden | Fixed: `[hidden] { display: none !important; }`. |

---

**Task:** T7.1–T7.3 — Rust first (owner request)   **Branch:** task/T7-rust-first   **Round:** 1

## What I changed
- `converter/pdf.rs`: `pdf_oxide` → Markdown (headings detected), `catch_unwind` around the parser, warning when no text (scanned).
- `converter/image.rs`: `ImageSize` (`imagesize`) + EXIF (`kamadak-exif`): ImageDescription, Artist, DateTimeOriginal,
  CreateDate, GPSPosition (exiftool format). `Format::Image`; detection by magic bytes (PNG/JPEG/GIF/WebP/TIFF; BMP needs `.bmp`).
- `native.rs` dispatches PDF/Image/else-anytomd; supports everything but `Unknown`.
- Router: Auto = native whenever supported; python for `Unknown`, or rescue on native `ConversionFailed` (adds warning).
- Parity: per-format floors (ADR-007). New fixtures: `pdf/report.pdf` (headings, list, table, 2 pages), `jpg/sample.jpg`
  (EXIF + GPS), `png/sample.png`; goldens via MarkItDown 0.1.10 + exiftool.
- Folder/app extension list includes images. UI banner/README/AGENTS/NOTICE updated.

## Checks
- [x] root fmt/clippy/test  - [x] app clippy/test (7) + npm test  - [x] `tauri build --debug`

## Decisions
- ADR-007 (Accepted by owner). ADR-005 superseded.

## Known gaps
- No Codex review yet: Codex hit its usage limit (resets ~1:05 PM). Review pending.
- T7.4 OCR, T7.5 more formats, T7.6 PDF tables, T7.7 native resource guard, T7.8 binary size added.

---

**Task:** T7.4 OCR + T7.9 menu-bar icon   **Branch:** task/T7-rust-first   **Round:** 1

## What I changed
- `crates/core/src/ocr.rs`: model search, cached `ocrs` engine, `read_text` (size limits, panic-safe), `decode`
  (alloc limit), `OcrDescriber` for anytomd. `ConvertOptions { ocr: true, ocr_models: None }`.
- Images: `## Text in image`. PDF: per-page text + OCR of page images (scanned page → OCR is the body).
  DOCX/PPTX/XLSX pictures: OCR → alt text (not .xls: anytomd bug, T7.10).
- CLI `--no-ocr` (convert + watch). App: OCR checkbox (persisted), models bundled as resources.
- `scripts/fetch_ocr_models.sh` (SHA-256 checked), CI fetches models. Fixtures: `png/scan.png`,
  `pdf/scanned.pdf`, `pdf/mixed.pdf`, `docx/poster.docx` (+ goldens; parity runs with OCR off).
- App tray: `app/src-tauri/src/tray.rs` — menu-bar template icon; menu Open / Convert Files… / Convert Folder… / Quit.
  Closing the window hides it (stays in menu bar, watch keeps running); Dock click reopens.

## Checks
- [x] root fmt/clippy/test (OCR tests run when models present; skip otherwise)  - [x] app clippy/test + npm test
- [x] release `.app` built with models in `Contents/Resources/models`; launched OK.

## Known gaps
- Tray menu not verified visually (computer-use locked by another session); human should check the menu bar.
- Release .app 39 MB (> 20 MB target) → T7.8.

### Round 2 (fixes for REVIEW round 1)
| # | Finding | Fix |
|---|---|---|
| 1 | `RunEvent::Reopen` macOS-only → Win/Linux build break | `#[cfg(target_os = "macos")]` on the handler (`app/src-tauri/src/main.rs`). App CI job (ubuntu) added on `task/T5-release`. |
| 2 | Office OCR unbounded (per placement) | `OcrDescriber` caches by image bytes and caps distinct images at `MAX_OCR_IMAGES` (300, shared with PDF); over-budget → one warning. Test `describer_caches_and_caps_images`. 200-placement DOCX: 39 s → 0.23 s. |
| 3 | Linux packages: models not found | App passes `resource_dir()/models` as `ocr_models`. |
| 4 | Windows tray left click opens window + menu | `show_menu_on_left_click(cfg!(target_os = "macos"))`. |
| 5 | Corrupt models reported as "missing" in Office | Describer carries the real reason; `office_warnings` shows it. |

---

**Task:** T7.12 page OCR + Tesseract languages   **Branch:** task/T7.12-tesseract-page-ocr   **Round:** 1

- `ocr.rs`: `Ocr` enum (ocrs | Tesseract CLI), `engine()` picks by `ocr_lang`; `valid_lang`; `tesseract()`
  writes a PNG to a private temp dir and runs `tesseract <png> stdout -l <lang>` via `python::run_program`.
- `pdf.rs`: `needs_page_ocr` / `is_junk`; `page_text` renders the page (RawRgba8) and OCRs it; budget shared
  with image OCR; junk pages dropped + warning.
- `python.rs`: `run_program` (shared spawn + timeout + process-group kill), `find_executable` extra dirs.
- CLI `--ocr-lang`, app "OCR language" field. Tests: lang validation, Tesseract scan/page (skip if not
  installed), junk detection.
- Known: page OCR is sequential (~0.7 s/page with ocrs at 200 dpi); 151-page scan took ~110 s.

### T7.12 round 2 (fixes for REVIEW round 1)
| # | Finding | Fix |
|---|---|---|
| 1 | OCR problem hidden on multi-page PDFs; blank pages joined as `---` | `pages()` returns how many pages needed OCR; if OCR can't run, one warning with the reason. All-blank PDF → `""`. Test `multi_page_blank_pdf_reports_ocr_problem` (new fixture `pdf/scanned2.pdf`). |
| 2 | Junk filter dropped real "Q? A?" | `?` counts only in runs ≥3; needs ≥8 bad chars and >25%. |
| 3 | Short real pages replaced by OCR | Whole-page OCR only for pages with no text or junk; short pages keep text (+ picture OCR). |
| 4 | Same OCR failure repeated per page | Warnings de-duplicated. |

---

**Task:** T7.5 more native formats   **Branch:** task/T7.5-more-formats   **Round:** 1

- New `Format`s: Ipynb, Xml, Rss, Code, Epub, Zip, Msg (detect by content first: EPUB/ZIP by zip contents,
  MSG by OLE + `__substg1.0_`, RSS/Atom by root element, notebooks by `cells`+`nbformat`).
- `converter/xml.rs` (quick-xml, already in tree via anytomd; no DTD/external entities), `epub.rs`
  (container → OPF → spine; hrefs resolved inside the archive only), `archive.rs` (ZIP: each entry via
  NativeBackend, one level, `## File:` sections, entries never touch disk), `rss.rs`, `msg.rs` (**new dep
  `cfb`**, small pure-Rust OLE reader; streams capped 32 MB; attachments listed only).
- Ipynb/Xml/Code go to anytomd (Code passes the real extension for the fence language).
- Fixtures + MarkItDown goldens for each; parity floors set from measured scores (xml floor 0: upstream
  echoes raw XML, we pretty-print).
- Known: ZIP entries each get the full per-file limits (bounded by outer zip-bomb check + entry count).

### T7.5 round 2 (fixes for Codex REVIEW round 1)
| # | Finding | Fix |
|---|---|---|
| 1 | XML pretty-print grows quadratically | XML and code no longer go through anytomd: new `converter/code.rs` fences the text verbatim (output ≈ input). Test with 1,000-deep nesting. |
| 2 | EPUB spine repeats bypass budget | Each chapter path converted once; total chapter bytes capped by `max_unzipped_bytes`, warning when cut. Test: 100 refs → 1 copy. |
| 3 | Substring detection | XML kind from the real root element (quick-xml, comments/doctype skipped; `<rss`/`<feed` without declaration too); notebook needs top-level `cells` array + `nbformat` (serde_json). Regression tests. |
| 4 | Atom XHTML bodies lost | `Elem.inner` byte range; `type="xhtml"` (or element-only) bodies converted from the raw subtree. Test. |
| 5 | Code extensions unsupported/unfenced | Own fence for every `CODE_EXTENSIONS` entry with a language tag; fence longer than any backtick run. Test over the full list. |
| 6 | MSG silent truncation | Streams read to limit+1: over-limit → cut + warning; read errors → warning. MSG now returns warnings. Test. |
| 7 | ANSI MSG decoded as UTF-8 | `001E` strings decoded with PidTagMessageCodepage / PidTagInternetCodepage (`codepage` + `encoding_rs`), Windows-1252 fallback. Test. |

Suggestions: XML parity floor raised to 0.4 (now 0.5). App lockfile refreshed on merge (nested worktree confuses cargo). Legacy .doc/.ppt stay on Python (TASKS wording). New deps: `codepage`, `encoding_rs` (both tiny; encoding_rs already in tree via anytomd), `serde_json`.

### T7.5 round 3 (fixes for Codex REVIEW round 2)
| # | Finding | Fix |
|---|---|---|
| 1 | HTML-only MSG body lost (non-UTF-8) | `decode_html`: UTF-8 if valid, else `<meta charset>`, else message code page; conversion errors → warning. Test. |
| 2 | Feed conversion cubic | Child index (`kids`) built once; all child/link/body lookups use it. Test: 20,000 entries < 10 s (≈ instant). |
| 3 | Atom `type="text"` parsed as HTML | Atom `content`/`summary`: `text` (default) literal, `html` escaped HTML, `xhtml` markup; RSS bodies stay HTML. Tests for all three. |

### T7.5 round 4 (fix for Codex REVIEW round 3)
| # | Finding | Fix |
|---|---|---|
| 1 | Non-UTF-8 feeds lose characters | `xml::decode`: BOM → valid UTF-8 → `<?xml encoding="…"?>` label (encoding_rs) → lossy. Used for feeds and plain XML. Tests: ISO-8859-1 feed keeps `Café`/`Résumé`/`Déjà vu`; BOM handling. |

### T7.5 round 5 (fix for Codex REVIEW round 4)
| # | Finding | Fix |
|---|---|---|
| 1 | Generic RDF/XML treated as RSS | `rdf` root is a feed only if it declares `http://purl.org/rss/1.0/`; otherwise XML. Tests: generic RDF → Xml, RSS 1.0 → Rss. |

---

**Task:** T6.1 MCP server   **Branch:** task/T6.1-mcp (on top of T7.5)   **Round:** 1

- `crates/cli/src/mcp.rs`: `docdrop mcp [--no-ocr] [--ocr-lang L]`; methods initialize (echoes client
  protocol version), ping, tools/list, tools/call; notifications get no reply; parse error -32700, unknown
  method -32601; tool errors returned as `isError: true` text. Blank results are errors (T7.11 rule);
  warnings appended as an HTML comment.
- Tests: unit (URIs, protocol), integration `mcp_server_converts_a_file` (real stdio round-trip).
- README section for Claude Code / Claude Desktop.

### T6.1 round 2 (fixes for REVIEW round 1)
| # | Finding | Fix |
|---|---|---|
| 1 | UNC / network paths reachable | `check_local`: refuses `\\…`, `//…`, `\\?\UNC\…`, `/net/…`, non-Disk Windows prefixes, relative paths. |
| 2 | `file://` on Windows; remote hosts | Host must be empty/`localhost`; `/C:/…` → `C:/…`. |
| 3 | Bad UTF-8 line killed server | Lines read as bytes; bad line → -32700, loop continues (integration test). |
| 4 | Any protocol version echoed | Echo only supported versions, else newest. |
| 5 | JSON-RPC gaps | Non-object → -32600; id without method → -32600; unknown tool → -32602. |
| 6 | Huge output; relative paths | Output capped at 1,000,000 chars with a note; relative paths refused. |

---

**Task:** T7.6 PDF tables (ruled)   **Branch:** task/T7.6-pdf-tables   **Round:** 1

- Round 2 (honest rescope after review): pdf_oxide 0.3.78 already defaults `extract_tables` to true, so the
  `pdf.rs` line only *pins* it against upgrades. Reviewer confirmed ruled, zebra and simple borderless
  reportlab tables already become Markdown tables, with no false positives (2-column prose, lists,
  callouts) and no slowdown; MarkItDown scatters them one cell per line. Messy real-world borderless
  tables are unverified → new task T7.13.
- Fixture `pdf/tables.pdf` + golden; parity `UPSTREAM_WRONG` list skips the floor for that fixture
  (upstream output is wrong); unit test `ruled_table_becomes_markdown_table` pins ours.

---

**Task:** T7.8 Binary size   **Branch:** task/T7.8-binary-size   **Round:** 1

- `[profile.release]` in both workspaces: `lto = "thin"`, `codegen-units = 1`, `strip = true`; `panic` stays
  `unwind` (pdf.rs and the OCR pool rely on `catch_unwind`); `opt-level` stays 3 (OCR/PDF are CPU-bound).
- Measured, release CLI (macOS arm64): 25.6 MB → 17.5 MB (−32%). (TASKS' 13.6 MB was before T7.5/T6.1/T7.6 added formats + MCP.) OCR speed unchanged (12-page scan 5.55 s → 5.39 s).
  Clean release build ≈ 8 min (was ≈ 3); CI release jobs get slower, PR CI (debug) unaffected.
- Not measured: the app bundle (installer target < 20 MB still unlikely: the OCR models alone are 12 MB).
- Not tried: `opt-level = "s"` (would slow OCR), fat LTO (much longer builds for ~1–2 MB).

### T7.8 round 1 review notes applied
- Baseline note added above; installer-size follow-up filed as T7.15. Release backtraces show addresses only
  (`strip = true`); switch to `strip = "debuginfo"` if readable backtraces are needed later.

**Task:** T7.14 Parallel page OCR   **Branch:** task/T7.14-parallel-ocr   **Round:** 1

- `pdf.rs::pages`: the main thread still extracts text and draws pages in order; pages that need whole-page
  OCR go through a bounded `sync_channel` (capacity = workers) to `ocr_workers()` scoped threads
  (cores/4, clamped 1..3). Results are re-sorted by page and applied after the loop; junk filtering moved
  after OCR (same rules). Per-image OCR on text pages stays sequential.
- Measured (release, M-series 10 cores): 12-page scan 5.55 s → 3.57 s; 151-page Devanagari PDF 110 s → 88 s
  (CPU-bound: ocrs already uses ~3.5 cores per page; 3 workers was slower).
- Memory: up to `2 × workers + 1` drawn RGB pages (queued + being read + the one being drawn), each ≤ 16 MP, plus
  transient render/OCR buffers.
- Test: `parallel_page_ocr_keeps_page_order` (new 4-page fixture `pdf/scanned_pages.pdf`, needs models).
- Panics in a worker propagate through `thread::scope` to the existing `catch_unwind`.

### T7.14 round 2 (fixes for Codex REVIEW round 1)
| # | Finding | Fix |
|---|---|---|
| 1 | Worker panic could deadlock the producer | Pool moved into `with_workers`; each job runs in `catch_unwind` → "OCR crashed on this page" error, so workers never die and the queue drains. A failed send is recorded as an error, never blocks. |
| 2 | Deterministic concurrency test | `worker_pool_keeps_order_and_survives_panics`: 3 workers, reverse completion order, a panicking job, a pre-failed job → exact sorted results; 1 always-panicking worker × 20 jobs does not hang. No models needed. |
| 3 | Memory description | HANDOFF corrected to `2 × workers + 1` pages. |
