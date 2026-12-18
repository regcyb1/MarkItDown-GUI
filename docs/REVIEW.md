# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T7.12 Page OCR + optional Tesseract languages
**Round:** 1
**Verdict:** CHANGES REQUESTED

## Checks run

Reviewed `git diff main...HEAD` (8e3649e), HANDOFF T7.12 and ADR-010. Tesseract 5.5 is installed (`eng` only), so the Tesseract tests ran.

| Check | Result |
|---|---|
| Root `cargo fmt --all -- --check` | PASS |
| Root `cargo clippy --workspace --all-targets -- -D warnings` | PASS, zero warnings |
| Root `cargo test --workspace` | PASS: 11 CLI, 61 core unit, 6 parity, 8 doc tests |
| App `cargo clippy --all-targets -- -D warnings` / `cargo test` | PASS / 7 tests |
| `cd app && npm test` | PASS: 1 test |
| Manual: hand-made 2-page PDF with no text, `--ocr-lang "bad;x"` | **No warning at all**, `ok`, exit 0, writes a `.md` containing only `---` (finding 1) |
| Same PDF, `--ocr-lang zzz` | One identical "Tesseract failed … language pack for zzz" warning per page, then the `---`-only `.md` is written (findings 1 and 4) |
| Same invalid language on the 1-page `scanned.pdf` | Warning shown, as expected (the 1-page case works) |
| Manual: 3-page PDF with real Helvetica text "Appendix A" / "Total: $1,250.00" / "Q? A?" | With OCR off: page 3 is **deleted** as junk, and the warning blames fonts. With OCR on: pages 1-2 lose their `#` heading (OCR text replaces the real text), and page 3 is still deleted (findings 2 and 3) |

## Acceptance criteria

The feature works for its main case. Tesseract (`eng`) reads `scanned.pdf` and `scan.png`, a missing language gives a clear error on single images and pages, and the CLI `--ocr-lang` (convert and watch) and app `ocrLang` settings reach core. Tauri maps the camelCase `ocrLang` to the `ocr_lang` parameter, the same way as `backendName`. An empty value is sent as `null`, and the setting is persisted.

Two failure modes are not handled well: (1) OCR that can't run fails silently on multi-page PDFs, and (2) legitimate short pages get rewritten or dropped.

## Findings

**1. BLOCKING — Problems with the OCR language are hidden on multi-page PDFs, and an empty `.md` of `---` lines is written.** `crates/core/src/converter/pdf.rs:25-41, 101`
- Problem: `ocr_problem` (invalid `ocr_lang`, Tesseract not found, models missing) is only reported when `markdown.trim().is_empty()`. Pages are joined with `\n\n---\n\n`, so any PDF of 2+ pages is never "empty", even when every page is blank or was cleared as junk.
- Failure (reproduced): a user sets an OCR language with a typo (`bad;x`), or sets `nep` without Tesseract installed, then converts a multi-page CorelDRAW/scanned PDF, which is exactly the T7.12 case. They get no warning about the language or Tesseract. The CLI reports `ok`, and a `.md` containing only `---` is written. The app shows it as done and auto-saves it. This also gets around T7.11 ("never write an empty `.md`") for the documents this task targets. The only remaining hint, "set an OCR language, e.g. nep", tells them to do what they already did.
- Fix: (a) when `ocr_problem` is `Some`, always add it, or at least whenever any page needed OCR. (b) If every page is blank after trimming, return `""` instead of the joined separators, so the blank warnings and T7.11 apply. Add a test with a 2-page textless PDF and an invalid `ocr_lang`. A hand-made 2-page PDF is about 15 lines of bytes and could go in `make_fixtures.py`.

**2. SUGGESTION (important) — The junk filter deletes short real pages that contain `?`.** `pdf.rs:111-120` and the clearing in the page loop
- Problem: `is_junk` treats any `?` as a replacement mark and uses a 25% ratio with no minimum count. A real short page such as "Q? A?" (4 visible chars, 2 `?`) counts as junk. It is cleared even with OCR off and blamed on fonts, so legitimate text is lost.
- Fix: count only runs of `?` (e.g. 3 or more in a row), plus U+FFFD, private-use and control chars, and require a minimum number of bad chars (e.g. 8 or more) before calling a page junk. Add a short-page case to `junk_detection`.

**3. SUGGESTION — Real short pages are replaced with OCR text, losing their Markdown.** `pdf.rs:61-66, 123-125`
- Problem: `needs_page_ocr` is true for any page with fewer than 16 visible chars, and `Ok(t) if !t.is_empty() => page = t` then replaces real extracted text. Verified: "# Appendix A" becomes "Appendix A". Title, divider and "Thank you" pages lose heading markup, can pick up OCR misreads, and each costs a 200 dpi render plus OCR.
- Fix: for pages with fewer than 16 chars that are not junk, keep the extracted text. Use OCR only when the page is empty, or append it as `**Text in image:**` like the image path does. Replace the page outright only when it is junk.

**4. SUGGESTION — The same OCR failure is warned once per page.** `pdf.rs:67, 175`
- Problem: when Tesseract fails for a config reason (missing language, can't start), every page emits the same `Page N: OCR failed (…)` warning. A 151-page scan gives 151 identical lines in the CLI and in the app's meta line.
- Fix: deduplicate by message, e.g. "OCR failed on N pages: …", or stop page OCR after the first failure that isn't about the image itself.

## Scope and security check

- **Subprocess:** `run_program` uses `Command::new(exe).args(...)` with no shell, `stdin` set to null, its own process group, and a timeout that kills the process group. Tesseract args are the temp PNG path (absolute), `stdout`, `-l` and the language. The language is validated as `[A-Za-z0-9_]+` joined by `+`, at most 64 chars, so it cannot start with `-` or contain path characters, and the tests cover that. The temp dir (`docdrop-ocr-*`) is a `TempDir` local to the function, so it is removed on every return path, including timeout.
- **`find_executable`:** the extra folders are searched after `PATH`, so `PATH` still wins. `/opt/homebrew/bin`, `/usr/local/bin`, `~/.local/bin` and `C:\Program Files\Tesseract-OCR` are normal install locations, so there is no new trust problem compared with `PATH` itself, which already includes user-writable folders. Note that this also changes how `markitdown` is found (intended, per ADR-010).
- **PDF page render:** `pdf_oxide` caps output at 16 MP (`DEFAULT_MAX_OUTPUT_PIXELS = 16_000_000`, `page_renderer.rs:168`), and the page images stay below the 40 MP OCR cap. Rendering runs inside the existing `catch_unwind` around `pages()`. `RgbaImage::from_raw` returns an error, not a panic, if the size is wrong. Render time on complex pages has no limit, which is tracked in T7.7.
- **Budget:** page OCR takes one unit per page from the shared 300 budget. Once the budget is used up, the image arm gets 0 and the existing warning fires. Correct.
- No new core `unwrap`/`expect`/`panic!`/`println!`. No runtime network.
- Owner decisions (external Tesseract that is not bundled, sequential page OCR) are not counted as findings.

## Summary

CHANGES REQUESTED. One blocker: on multi-page PDFs, an invalid language, missing Tesseract or missing models is never reported, and a `.md` of `---` separators is written, which also gets around T7.11. Three suggestions: the junk filter deletes short real pages containing `?`, short real pages are replaced by OCR text and lose their Markdown, and per-page OCR warnings repeat. Only `docs/REVIEW.md` was modified by this review.
