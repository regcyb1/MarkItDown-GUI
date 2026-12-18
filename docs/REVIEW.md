# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T7.12 Page OCR + optional Tesseract languages
**Round:** 2
**Verdict:** APPROVE

## Checks run

Re-reviewed `git show 7eeb773` against the round 1 findings and re-ran every round 1 repro. Tesseract 5.5 (`eng` only) is installed.

| Check | Result |
|---|---|
| Root `cargo fmt --all -- --check` | PASS |
| Root `cargo clippy --workspace --all-targets -- -D warnings` | PASS, zero warnings |
| Root `cargo test --workspace` | PASS: 11 CLI, 62 core unit (+`multi_page_blank_pdf_reports_ocr_problem`), 6 parity (new `scanned2` fixture/golden), 8 doc tests |
| Repro: 2-page blank PDF, `--ocr-lang "bad;x"` | `FAIL … no text found, nothing written (… OCR language "bad;x" is not valid …)`, exit 1, no file written |
| Repro: same, `--ocr-lang zzz`; also `fixtures/pdf/scanned2.pdf` | `FAIL … nothing written`, with the language-pack reason shown, no file written |
| New repro: page 1 has text, page 2 is blank, `--ocr-lang "bad;x"` | Text kept, plus warning `1 page(s) without text were not read. OCR language "bad;x" is not valid …` |
| Repro: "Appendix A" / "Total: $1,250.00" / "Q? A?" PDF, OCR off and on | All three pages kept with their `#` headings, identical with and without OCR, no junk warning |

This commit does not touch `app/`, so the app checks from round 1 still stand.

## Previous findings verified

| Round 1 finding | Result |
|---|---|
| 1 BLOCKING: OCR problem hidden on multi-page PDFs; `---`-only `.md` | FIXED. All-blank pages now give `""`, so the "no text" warnings and T7.11's no-write rule apply. When some pages needed OCR and none could run, a new `needed > 0 && engine.is_none()` branch reports the reason (invalid language, Tesseract or models missing). Covered by the test plus my repros |
| 2 Junk filter drops short real pages with `?` | FIXED. `?` counts only in runs of 3 or more, and a page needs at least 8 bad characters to be junk. "Q? A?" is kept. CorelDRAW-style junk still trips the filter because whitespace is ignored, so `??? ?? ????` forms one run |
| 3 Short real pages replaced by OCR text | FIXED. `needs_page_ocr` is now "no visible text, or junk", so "# Appendix A" keeps its heading. Short pages still get their pictures OCR'd on the image path |
| 4 Duplicate per-page OCR warnings | **Partly fixed.** Exact duplicates are removed, but per-page messages include the page number (`Page 1: …`, `Page 2: …`), so they stay distinct. With a missing language pack, a 151-page scan still lists 151 near-identical lines (2 in my 2-page repro). Non-blocking; see below |

## Findings

No blocking findings.

**SUGGESTION — Finding 4 is still open.** `crates/core/src/converter/pdf.rs` (`Page {}: OCR failed ({e}).` in the page loop and in `image_texts`). Fix: group by reason, e.g. collect `e -> Vec<page>` and emit "OCR failed on pages 1–151: …". Or stop page OCR after the first Tesseract start/language error, since every later page will fail the same way.

**NIT:** if the last page is blank and earlier pages have text, the output ends with a stray `---` separator (seen in the new repro). Cosmetic only; dropping trailing empty pages before the join would fix it.

## Scope and security check

The changes are confined to `pdf.rs`, a new synthetic fixture plus golden, and the fixture script. No new subprocess or path handling. No core `unwrap`/`panic`/`println`. The dedupe uses a `HashSet` on warning strings and preserves order.

## Summary

APPROVE. The blocker and both important suggestions are fixed and verified by re-running each repro. One non-blocking suggestion remains: per-page OCR failures are still repeated once per page. Only `docs/REVIEW.md` was modified by this review.
