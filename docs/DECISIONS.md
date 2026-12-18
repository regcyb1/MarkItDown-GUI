# Architecture Decisions

Short records of choices that shape the project. Newest at the bottom.
Format: context → decision → consequences. Only the human marks a decision "Accepted".

---

## ADR-001 — Rust core with a Python fallback, not a full rewrite on day one
**Status:** Proposed

**Context:** Microsoft's MarkItDown is Python and has the best conversion quality, especially for PDF.
Pure-Rust ports exist (`anytomd`, `markitdown` crate, `markdownify`) and handle Office formats well,
but PDF quality in Rust is weaker and some ports skip PDF entirely.

**Decision:** Build DocDrop in Rust behind a `Converter` trait with two backends: `native` (Rust crates)
and `python` (MarkItDown CLI as a subprocess). Office formats default to native; PDF defaults to python.
Formats move to native only after parity tests pass.

**Consequences:** Small, fast app that works without Python for most files; PDF needs Python installed
until a native option is good enough. We get Microsoft's upstream improvements for free on the python path.

---

## ADR-002 — Wrap upstream, don't fork
**Status:** Proposed

**Context:** Forking MarkItDown means merging upstream fixes by hand forever.

**Decision:** Depend on MarkItDown (as an installed CLI) and on Rust crates as normal dependencies.
Fork a crate only if we must patch it, and then upstream the patch.

**Consequences:** Less code to maintain; Dependabot keeps dependencies fresh.

---

## ADR-003 — Tauri 2 for the desktop UI
**Status:** Proposed

**Context:** Need a small cross-platform desktop app with drag-and-drop.

**Decision:** Tauri 2 (Rust backend, web UI). Plain HTML/CSS/TS or a light framework; agent proposes in T4.1.

**Consequences:** Installers are small; UI is web tech, easy for agents to build and change.

---

## ADR-004 — Core API refinements (T1)
**Status:** Proposed

**Context:** SPEC §3 sketches the core API. Building it surfaced three gaps.

**Decision:**
- `Converter::convert` takes an extra `ext_hint: Option<&str>` so the python backend can give
  MarkItDown the right extension for formats we classify as `Unknown` (images, audio, EPUB…).
  The hint is sanitised to `[a-z0-9]{1,10}` before use in a temp file name.
- `ConvertOptions` adds `max_unzipped_bytes` (500 MiB) and `max_zip_entries` (10 000) for the zip-bomb guard.
  We check declared sizes, then decompress every entry with a running cap (headers can lie).
- `Router { native, python }` is public so callers/tests can swap the MarkItDown executable.
- `anytomd` is used with `default-features = false` (drops `reqwest`/async Gemini). It still pulls
  `ureq` and `clap` unconditionally; we never call its Gemini describer, so no network happens.
  Revisit if binary size matters (T5.1 target < 20 MB).

**Consequences:** Slight deviation from SPEC signature; behaviour is otherwise as specified.

---

## ADR-005 — Auto routing follows parity results (T3.3)
**Status:** Superseded by ADR-007

**Context:** AGENTS.md/SPEC §4: formats move to native only when parity passes (every fixture ≥ 0.90
similarity to Python MarkItDown + same heading/table/list counts). First run (markitdown 0.1.10, anytomd 1.3.2):

| Format | Score | Structure | Main gap |
|---|---|---|---|
| CSV, HTML, TXT | 1.000 | ok | — |
| XLS / XLSX | 0.83 / 0.82 | ok | floats `3` vs `3.0`, `Unnamed: 1` header for merged cell |
| JSON | 0.67 | ok | native wraps in ```json fence and sorts keys |
| DOCX | 0.61 | mismatch | native drops bullets from `List Bullet` style paragraphs |
| PPTX | 0.55 | mismatch | different slide header / notes layout |

**Decision:** `Format::native_default()` = CSV, HTML, TXT. Auto: native for those; otherwise python if
installed; otherwise native if it supports the format (offline users still get output). `--backend native`
forces native for everything. The parity test enforces the threshold for exactly the `native_default()` set.

**Consequences:** With MarkItDown installed, Office files go through Python (slower, ~1 s startup) until
native parity improves. Promoting a format = edit `native_default()` + record here.

---

## ADR-006 — Desktop app shape (T4)
**Status:** Proposed

**Decision:**
- `app/src-tauri` is its **own Cargo workspace** (excluded from the root one), so `cargo test --workspace`
  and CI for core/CLI stay fast and need no webview system libraries.
- UI is **plain HTML/CSS/JS** in `app/ui`, using Tauri's global API (`withGlobalTauri`). No bundler, no npm
  runtime deps; only `@tauri-apps/cli` as a dev dependency.
- Preview rendering happens in Rust (`pulldown-cmark`) with raw HTML turned into text, plus a strict CSP and
  link clicks blocked, so a document can't inject script or navigate the window.
- Settings persist in the webview's `localStorage`. Watch mode is a Rust `notify` watcher that emits
  `watch-file` events; the UI converts and auto-saves those files.
- Output writes go through `docdrop_core::write_output` (never overwrites the source).

**Consequences:** Small, dependency-light app. If the UI grows a lot, revisit a framework.

---

## ADR-007 — Rust first: native PDF and images, Auto = native whenever possible (T7)
**Status:** Accepted (owner: "I want everything in Rust as possible")

**Context:** ADR-005 sent Office files to Python when MarkItDown was installed. The owner wants Rust
wherever it can do the job. Probing showed Rust can also beat upstream on PDF: `pdf_oxide` (MIT/Apache,
pure Rust) gives real headings and bullets where MarkItDown's pdfminer output shows `(cid:127)` bullets
and splits tables into single cells. Upstream images = exiftool metadata + optional OpenAI caption; no OCR.

**Decision:**
- Native PDF via `pdf_oxide` (`default-features = false`: no OCR/ML/network deps). Parser panics are caught
  and turned into errors. Empty text → warning that the PDF may be scanned (OCR not supported yet).
- Native images (PNG/JPEG/GIF/WebP/BMP/TIFF): `ImageSize` via `imagesize`, EXIF via `kamadak-exif`, same
  `Key: value` lines as MarkItDown/exiftool (plus `ImageDescription`, which upstream leaves out).
- Auto: native for every format it reads; python only for `Unknown` formats, or to **rescue** a file when
  native returns `ConversionFailed` (result carries a warning saying so).
- Parity test is now a regression guard with per-format floors from measured scores
  (CSV/HTML/TXT/PNG 1.0, JPG 0.91, XLS(X) ~0.82, JSON 0.67, DOCX 0.61, PPTX 0.55, PDF low because the
  reference is worse). `Format::native_default()` removed.

**Not done (tasks added):** OCR for scanned PDFs/images (T7.4, e.g. `ocrs`, needs bundled model files);
LLM image captions (v2, needs network + key); IPTC/XMP title/keywords for images.

---

## ADR-008 — OCR in Rust with ocrs (T7.4)
**Status:** Accepted (owner asked for OCR in Rust)

**Decision:**
- `ocrs` + `rten` (pure Rust, MIT/Apache). Models are ONNX files fetched once by
  `scripts/fetch_ocr_models.sh` (SHA-256 checked) into `models/` (git-ignored) and bundled with the app.
  **No download at runtime.** Search order: `ConvertOptions::ocr_models`, `$DOCDROP_OCR_MODELS`,
  `models/` next to the exe, macOS `Resources/models`, `../share/docdrop/models`, dev checkout.
- Uses: images (`## Text in image`), PDF pages (scanned page → OCR text is the page; mixed page →
  `**Text in image:**` block), pictures inside DOCX/PPTX/XLSX (OCR text becomes alt text via anytomd's
  `ImageDescriber`). On by default; `--no-ocr` / app toggle.
- Limits: images > 40 MP skipped, < 16 px skipped, 300 images per PDF, decode alloc cap 512 MB, engine panics caught.
- Models missing → conversion still works, one warning explains how to install them.
- Parity runs with OCR off (upstream has none).
- Dev/test builds optimise all dependencies (`opt-level = 3`): rten is ~100× slower unoptimised.

**Licence:** model weights are CC BY-SA 4.0 (trained on HierText). We redistribute them unmodified with
the required attribution in NOTICE; our code stays MIT. Release CLI/app size grows by the ~12 MB of models.

---

## ADR-009 — Release pipeline (T5.1, T5.3, T6.3)
**Status:** Accepted

Tag `v*` → GitHub Actions builds the app with `tauri-action` (macOS arm64 + x64, Windows, Linux) and CLI
archives (binary + `models/`) into a **draft** release; a human publishes it. Builds are unsigned for now
(README explains Gatekeeper/SmartScreen); code signing is a later task. Changelog: Keep a Changelog.

---

## ADR-010 — Page OCR and optional Tesseract for non-Latin scripts (T7.12)
**Status:** Accepted (owner: "do what's possible")

- PDF pages with no usable text (fewer than 16 visible characters, or >25% replacement marks because the
  fonts have no character map) are drawn with `pdf_oxide`'s pure-Rust renderer (200 dpi, 16 MP cap) and
  OCR'd whole. Pages still junk after OCR are dropped with one warning instead of emitting `????`.
- `ocrs` reads Latin script only. `ConvertOptions::ocr_lang` (CLI `--ocr-lang`, app "OCR language")
  switches OCR to an **installed** `tesseract` with those language codes (validated `[A-Za-z0-9_+]`,
  passed as separate args, timeout + kill via the shared runner). Not bundled: keeps the app pure Rust
  and small; users install `tesseract` + language packs themselves.
- Executable search adds `/opt/homebrew/bin`, `/usr/local/bin`, `~/.local/bin` (and Tesseract's
  Windows folder) because GUI apps get a minimal PATH. Also fixes finding `markitdown` from the app.

---

## ADR-011 — MCP server without `rmcp` (T6.1)
**Status:** Accepted

The stdio MCP transport is newline-delimited JSON-RPC; DocDrop needs only `initialize`, `ping`,
`tools/list` and one `tools/call` tool. A ~150-line synchronous implementation with `serde_json`
(already in the tree) avoids `rmcp` + `tokio` and keeps the binary small. Local paths and `file://`
URIs only — `http(s)`/`data:` URIs are refused (no network at runtime). Revisit if we need
resources, prompts, progress notifications or the HTTP transport.
