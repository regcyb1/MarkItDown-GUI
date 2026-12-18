# Changelog

All notable changes are listed here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- EPUB (chapters in reading order), ZIP (each supported file inside), Outlook `.msg` (headers, body,
  attachment names), RSS/Atom feeds, Jupyter notebooks, XML (verbatim, fenced) and source code (fenced,
  with language) — all in Rust.
- Whole-page OCR for PDF pages without usable text; optional Tesseract (`--ocr-lang nep`) for
  non-Latin scripts.
- `docdrop mcp`: MCP server (stdio) with a `convert_to_markdown` tool for AI apps; local files only.

### Changed
- Release builds are about a third smaller (thin LTO, one codegen unit, stripped symbols).
- Scanned PDFs are read faster: pages are OCR'd in parallel (≈1.5× on a 10-core Mac).

### Fixed
- Never writes an empty `.md`; explains why a file produced no text.

## [0.1.0] - 2026-12-18

First public release.

### Added
- Pure-Rust conversion to Markdown for PDF, DOCX, PPTX, XLSX, XLS, CSV, JSON, HTML, TXT and images
  (size and EXIF metadata).
- OCR in Rust (`ocrs`): text in images, scanned PDF pages and pictures inside DOCX/PPTX/XLSX;
  `--no-ocr` and an app toggle. Models are bundled; nothing is downloaded at runtime.
- Optional MarkItDown (Python) backend for other formats, and as a fallback when the built-in converter fails.
- `docdrop` CLI: files, folders, `--stdout`, `-o DIR`, `--backend`, `watch` subcommand.
- Desktop app (Tauri 2): drag and drop, preview, copy/save, folder watch, menu-bar / tray icon.
- Safety limits: 100 MB input, zip-bomb checks, subprocess timeout, never overwrites the input.

[Unreleased]: https://github.com/regcyb1/MarkItDown-GUI/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/regcyb1/MarkItDown-GUI/releases/tag/v0.1.0
