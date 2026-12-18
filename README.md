# DocDrop

Drag-and-drop documents (DOCX, PPTX, XLSX, CSV, HTML, PDF…) and get clean Markdown
ready to paste into Claude, ChatGPT or a local model. Fast, local, offline.

> **Status:** early development. Features below are the plan; see `docs/TASKS.md` for progress.

- Native Rust conversion for Office, CSV, JSON, HTML and text files.
- Optional fallback to the Python [MarkItDown](https://github.com/microsoft/markitdown) CLI
  for PDF and anything else (`pip install 'markitdown[all]'`).
- No uploads, no accounts, no telemetry.

Powered by Microsoft's open-source MarkItDown. DocDrop is an independent project and
is not affiliated with or endorsed by Microsoft.

## Build

```bash
cargo build --release
./target/release/docdrop --help
```

## License

MIT — see [LICENSE](LICENSE). Third-party notices: [NOTICE](NOTICE).
