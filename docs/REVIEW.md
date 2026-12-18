# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T7.1–T7.4 + T7.9 (Rust first: native PDF/images, Auto = native, OCR, tray icon)
**Round:** 1
**Verdict:** CHANGES REQUESTED

## Checks run

Read AGENTS.md, LOOP, TASKS Phase 7, HANDOFF (both T7 sections) and ADR-007/008. Reviewed `git diff main...task/T7-rust-first` (3 commits). OCR models are present in `models/`, so the OCR tests ran rather than skipped.

| Check | Result |
|---|---|
| Root `cargo fmt --all -- --check` | PASS |
| Root `cargo clippy --workspace --all-targets -- -D warnings` | PASS, zero warnings |
| Root `cargo test --workspace` | PASS: 9 CLI, 55 core unit, 6 parity, 8 doc tests |
| App `cargo clippy --all-targets -- -D warnings` | PASS (macOS host only) |
| App `cargo test` | PASS: 7 tests |
| `cd app && npm test` | PASS: 1 test |
| Manual: CLI with corrupt model files (`DOCDROP_OCR_MODELS` → garbage `.onnx`) | No panic. Warning `Could not start OCR: incompatible model…`; conversion succeeds |
| Manual: DOCX with one picture referenced 200 times (54 KB) | 200 OCR runs, 39 s wall / 177 s CPU (see finding 2) |
| Windows/Linux app build | Not run: only `aarch64-apple-darwin` target installed, and CI does not build `app/`. Finding 1 was confirmed by reading the source of the locked `tauri 2.13.1` |

## Acceptance criteria

| Task | Assessment |
|---|---|
| T7.1 | Met. `pdf_oxide`, headings/lists, `catch_unwind`, scanned-PDF warning, tests |
| T7.2 | Met. Size + EXIF fields + GPS in exiftool format, fixtures and tests |
| T7.3 | Met. Auto = native when supported; python for Unknown and for rescue after a native `ConversionFailed`; parity floors |
| T7.4 | Met functionally. Resource bound missing for Office pictures (finding 2) |
| T7.9 | Not met on Windows: the app does not compile there (finding 1). The macOS behaviour looks right: Quit and Cmd+Q still exit (tao has no `applicationShouldTerminate` hook, so `prevent_close` does not block them), the `main` label exists, and watch keeps running while hidden |

## Findings

**1. BLOCKING — App does not compile on Windows or Linux.** `app/src-tauri/src/main.rs:39`
- Problem: `tauri::RunEvent::Reopen` exists only under `#[cfg(target_os = "macos")]` (tauri-2.13.1 `src/app.rs:277-279`). The `if let tauri::RunEvent::Reopen { .. } = event` match has no cfg gate.
- Failure: `npm run tauri build` on Windows (SPEC: "Windows first") or Linux fails with "no variant named `Reopen`". CI does not catch it because it never builds `app/`.
- Fix: put `#[cfg(target_os = "macos")]` on that `if let` (or on a small helper fn). Consider adding an app `cargo check` step to the Windows CI job so platform-only APIs get caught.

**2. BLOCKING — OCR of Office pictures has no budget, so a tiny DOCX/PPTX can use unbounded CPU.** `crates/core/src/ocr.rs:140-163`, `crates/core/src/converter/native.rs:73-84`
- Problem: anytomd calls `describe()` once per image *placement* (`ooxml_utils.rs` `resolve_image_placeholders` loops over `image_infos`), not once per unique image. `OcrDescriber` OCRs every call. It has no count limit and no cache. The PDF path caps OCR at `MAX_OCR_IMAGES = 300` for exactly this reason (ADR-008 "300 images per PDF"); the Office path skips that cap.
- Failure: reproduced. `fixtures/docx/poster.docx` with its picture paragraph repeated 200× is 54 KB. `docdrop --stdout` ran OCR 200 times: 39 s wall, 177 s CPU. Each extra reference adds about 781 bytes before compression, so a sub-megabyte DOCX with tens of thousands of references runs for hours. The zip-entry and unzipped-size limits do not trigger, and there is no cancel. This is separate from T7.7 (no wall-clock timeout): the per-document image budget already exists for PDF and is simply missing here.
- Fix: give `OcrDescriber` a budget, e.g. `AtomicUsize` starting at `MAX_OCR_IMAGES`, shared with the PDF constant. Past the budget, return `Err(NO_TEXT…)` or a marker that collapses into one "Only the first N images were read with OCR." warning. Optionally cache results by image bytes (or a hash of them) so repeated placements cost one OCR. Add a test with a repeated-picture DOCX that checks the number of OCR calls stays within the budget.

**3. SUGGESTION — Linux bundles will not find the bundled models.** `crates/core/src/ocr.rs:35-44`, `app/src-tauri/src/commands.rs:45`
- Problem: Tauri puts resources in `resource_dir()`. On Linux deb/rpm/AppImage that is `/usr/lib/<product>` (tauri-utils `platform.rs` `resource_dir_from`). The search list only covers `exe_dir/models` (Windows ✓), `../Resources/models` (macOS ✓) and `../share/docdrop/models`. The app never sets `ConvertOptions::ocr_models`.
- Failure: on an installed Linux package, OCR always warns "model files are missing" even though they shipped.
- Fix: in the app, pass `app.path().resource_dir()?.join("models")` as `ocr_models`. Tauri then resolves the path on every platform, and the guessing stays for the CLI only. Linux comes after Windows/macOS, so this is non-blocking.

**4. SUGGESTION — Windows left-click on the tray does two things.** `app/src-tauri/src/tray.rs:24, 41-45`
- Problem: `.show_menu_on_left_click(true)` applies on Windows too (tauri docs: unsupported only on Linux), and the click handler also calls `show()` on non-macOS.
- Failure: on Windows a left click both opens the window and pops the menu, which contradicts the comment at line 41.
- Fix: `.show_menu_on_left_click(cfg!(target_os = "macos"))`.

**5. SUGGESTION — Broken models in DOCX/PPTX are reported as "missing".** `crates/core/src/converter/native.rs:78`
- Problem: `Err(_) => OcrDescriber(None)` throws away the load error, and `office_warnings` maps it to `MODELS_MISSING`. Verified: with corrupt model files, PNG reports "Could not start OCR: incompatible model…" while DOCX reports "OCR model files are missing".
- Fix: keep the engine error string (e.g. `OcrDescriber(Err(String))`) and show that one warning instead.

## Scope and security check

- No non-test `unwrap`/`expect`/`panic!`/`println!` in the new core files (`ocr.rs`, `pdf.rs`, `image.rs`, `native.rs`, `router.rs`, `detect.rs`).
- Input size is still validated for PDF and images (`validate` runs first in `NativeBackend::convert`). `pdf_oxide` has its own 100 MB per-stream decompression cap. Image decode checks the pixel count from the header before decoding, with a 512 MB `max_alloc`. PDF images check pixels before decoding, and the PDF budget counts only OCR'd images.
- OCR panics are caught (`read_text`, and the whole PDF `pages()`). Corrupt models fail cleanly with no panic and no poisoned mutex. The engine-cache mutex is held while models load, but OCR runs on an `Arc` clone with the lock released. Concurrent first conversions wait about a second for the load; that is fine.
- No runtime network: models come from local paths only, and the fetch script is build-time with a SHA-256 check.
- `detect.rs`: magic-byte sniffing for images comes after the PDF/ZIP/OLE checks, and BMP needs the `.bmp` extension. Tests cover `BMW notes` → Txt and PNG-with-.txt → Image.
- The router rescue only triggers on native `ConversionFailed` under Auto with python available. The fake-markitdown test covers it.
- CLI `--no-ocr` works for convert and watch and has a test. The app's OCR toggle is persisted, defaults to on for existing settings, and is passed to `convert`.
- Scope matches T7.1–T7.4/T7.9. Owner-accepted items (ADR-007/008, binary size T7.8, native timeout T7.7, .xls OCR T7.10) were not counted as findings.

## Summary

CHANGES REQUESTED. Two blockers: (1) the app fails to compile on Windows/Linux because of the macOS-only `RunEvent::Reopen`, and (2) Office-picture OCR has no budget, so a 54 KB DOCX costs 177 CPU-seconds and the cost grows linearly with repeated picture references. Three non-blocking suggestions. Only `docs/REVIEW.md` was modified by this review.
