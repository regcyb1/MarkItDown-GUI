# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T7.6 PDF tables
**Round:** 1
**Verdict:** CHANGES REQUESTED

## Checks run

Reviewed `git diff task/T6.1-mcp...HEAD` (b56e36c). Built release CLIs for this branch and for `task/T6.1-mcp` (a detached worktree, since removed) and compared `--stdout --no-ocr` output byte for byte.

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS, zero warnings |
| `cargo test --workspace` | PASS: 12 CLI, 69 core unit, 6 parity, 8 doc tests |
| Regression: `fixtures/pdf/{report,sample,mixed,scanned,scanned2}.pdf`, parent vs branch | Identical output |
| `fixtures/pdf/tables.pdf`, parent vs branch | **Identical output.** The parent already emits the Markdown table |
| Synthetic PDFs under `target/t76/` (not committed): two-column prose with column and header rules, bullets + HR + a boxed callout + numbered lines, zebra-fill table, borderless table, 40-page prose + grid tables | Identical output on both branches. No bogus tables: two-column prose, bullets and the boxed callout stay text. Zebra and **fully borderless** 3x4 tables both become Markdown tables |
| Performance, 40-page PDF with 40 grid tables | 0.06 s on both branches |

## Findings

1. **BLOCKING: the code change does nothing, and the docs describe a feature that was already there.** pdf_oxide 0.3.78's `ConversionOptions::default()` already sets `extract_tables: true` (`pdf_oxide-0.3.78/src/converters/mod.rs:405`), so `extract_tables: true, ..Default::default()` changes no behaviour. Every output I compared is byte-identical to the parent's, `tables.pdf` included, so `ruled_table_becomes_markdown_table` would also pass on the parent. The HANDOFF ("turns on"), the CHANGELOG line ("PDF: ruled tables become Markdown tables") and the code comment all claim new behaviour. Fix: keep the line if you want the setting stated outright, but say in the comment that it is the default and is written out to pin it. Drop the CHANGELOG entry or reword it, for example "PDF table output covered by a fixture/test". Correct the HANDOFF.
2. **BLOCKING: the T7.6 premise is wrong or unproven, and the task's acceptance is not addressed.** T7.6 says "`pdf_oxide` leaves borderless tables as text lines", and the HANDOFF repeats that borderless tables "still come out as text rows". Yet a plain borderless reportlab `Table` (no lines, no fill) comes out as a proper Markdown table on both branches (`target/t76/borderless.pdf` → `| Name | Qty | Price |…`). So nothing in this diff solves the task, and the claimed gap is not shown. Either produce a synthetic fixture that really fails (for example whitespace-aligned text drawn with `drawString` rather than a `Table`, or a multi-line cell layout) and fix it or file it as a new task, or rescope T7.6 to "verify and pin table extraction" and say so in TASKS/HANDOFF. Don't tick T7.6 as "borderless tables fixed" on the current evidence.
3. **Minor: doc comment now attaches to the wrong const.** In `crates/core/tests/parity.rs`, `UPSTREAM_WRONG` was inserted between the `FLOORS` doc comment and `FLOORS`, so rustdoc merges both comments onto `UPSTREAM_WRONG` and `FLOORS` has none. Move `UPSTREAM_WRONG` and its comment above the `FLOORS` comment, or below `FLOORS`.
4. **Minor: heading becomes bold, not `#`.** `tables.pdf` renders "Harvest Table" as `**Harvest Table**`, and the structure count shows `headings: 0`. This is the same on the parent, so it is not caused by this diff. The unit test could also assert the title text appears, so a future pdf_oxide change that drops it gets caught.

## Notes (no action needed)

- **Parity skip list:** justified and narrow. It has one entry (`pdf`/`tables`), keyed on format+stem, with a reason. The similarity is 0.000 because MarkItDown scatters the cells one per line (see the golden), so the pdf floor (0.05) can't be met. Native behaviour is pinned by the unit test. The row still prints in the parity report, which is good.
- **Test quality:** the exact-substring assertion (header, separator, first row) is a good pin against pdf_oxide upgrades. It does not prove anything this diff changed (finding 1).
- **Fixture:** synthetic, small, and reproducible via `make_fixtures.py pdf_tables`. Fine.
