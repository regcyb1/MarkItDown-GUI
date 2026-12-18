# DocDrop

Drag-and-drop documents (PDF, DOCX, PPTX, XLSX, CSV, HTML, images…) and get clean Markdown
ready to paste into Claude, ChatGPT or a local model. Fast, local, offline.

> **Status:** early development. Features below are the plan; see `docs/TASKS.md` for progress.

- Pure-Rust conversion for PDF, Word, PowerPoint, Excel, CSV, JSON, HTML, text and images
  (image size + EXIF metadata). No Python needed.
- Built-in OCR (pure Rust): reads text in images, scanned PDFs and pictures inside Office files.
- Optional fallback to the Python [MarkItDown](https://github.com/microsoft/markitdown) CLI
  for rarer types such as audio or old `.doc`/`.ppt` (`pip install 'markitdown[all]'`).
- No uploads, no accounts, no telemetry.

Powered by Microsoft's open-source MarkItDown. DocDrop is an independent project and
is not affiliated with or endorsed by Microsoft.

## Build

```bash
./scripts/fetch_ocr_models.sh   # once: OCR models (~12 MB) for text in images/scans
cargo build --release
./target/release/docdrop --help
```

## License

MIT — see [LICENSE](LICENSE). Third-party notices: [NOTICE](NOTICE).
