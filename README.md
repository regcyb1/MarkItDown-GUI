# DocDrop

[![CI](https://github.com/regcyb1/MarkItDown-GUI/actions/workflows/ci.yml/badge.svg)](https://github.com/regcyb1/MarkItDown-GUI/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/regcyb1/MarkItDown-GUI?include_prereleases)](https://github.com/regcyb1/MarkItDown-GUI/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**Drop documents in, get clean Markdown out** — ready to paste into Claude, ChatGPT or a local model.
Fast, local and offline. Written in Rust, with a small desktop app (Tauri 2) and a command-line tool.

- **Many formats, pure Rust:** PDF, Word (DOCX), PowerPoint (PPTX), Excel (XLSX, XLS), EPUB,
  Outlook (MSG), ZIP (every file inside), CSV, JSON, HTML, XML, RSS/Atom, Jupyter notebooks,
  source code, text and images (JPG, PNG, GIF, WebP, BMP, TIFF). No Python needed.
- **Built-in OCR:** reads text in images, scanned PDF pages and pictures inside Office files.
- **Desktop app:** drag and drop, live preview, copy or save, watch a folder, menu-bar / tray icon.
- **CLI:** convert files and folders, print to stdout, or watch a folder.
- **MCP server:** `docdrop mcp` lets Claude and other AI apps convert your local files.
- **Private:** no uploads, no accounts, no telemetry. Nothing leaves your machine.
- **Optional fallback:** for audio or old `.doc`/`.ppt`, DocDrop can call the Python
  [MarkItDown](https://github.com/microsoft/markitdown) CLI if you install it
  (`pip install 'markitdown[all]'`).

> **Status:** pre-1.0. Works well on everyday documents; complex PDF layouts and tables are still improving.

## Install

Download the latest build from [Releases](https://github.com/regcyb1/MarkItDown-GUI/releases):

| Platform | App | CLI |
|---|---|---|
| macOS (Apple Silicon / Intel) | `.dmg` | `docdrop-…-apple-darwin.tar.gz` |
| Windows | `.msi` / `-setup.exe` | `docdrop-…-windows-msvc.zip` |
| Linux | `.AppImage` / `.deb` / `.rpm` | `docdrop-…-linux-gnu.tar.gz` |

Builds are not code-signed yet:
- **macOS:** right-click the app → **Open** the first time (or `xattr -dr com.apple.quarantine /Applications/DocDrop.app`).
- **Windows:** SmartScreen → **More info** → **Run anyway**.

The CLI archive contains `docdrop` and a `models/` folder (OCR). Keep them together.

## Use

**App:** drop files or folders on the window. Pick a file to preview its Markdown, then **Copy** or **Save**.
Settings: output location, converter, OCR on/off, watch a folder. Closing the window keeps DocDrop
in the menu bar (tray); use **Quit** there to exit.

**CLI:**

```bash
docdrop report.pdf                  # writes report.md next to it
docdrop docs/ -o markdown/          # a whole folder, into markdown/
docdrop scan.png --stdout           # print to the terminal
docdrop slides.pptx --no-ocr        # skip OCR (faster)
docdrop watch inbox/ -o markdown/   # convert new or changed files automatically
```

| Option | Meaning |
|---|---|
| `-o, --output DIR` | Write `.md` files into DIR instead of next to each original |
| `--stdout` | Print Markdown instead of writing files |
| `--backend auto\|native\|python` | `auto` (default) uses the built-in Rust converter, MarkItDown only when needed |
| `--no-ocr` | Don't read text inside images and scanned pages |

Limits: inputs up to 100 MB; Office files are checked against zip bombs.

## Use from AI apps (MCP)

`docdrop mcp` runs a [Model Context Protocol](https://modelcontextprotocol.io) server with one tool,
`convert_to_markdown(uri)`, for local files (paths or `file://` URIs). Nothing is fetched from the network.

**Claude Code:** `claude mcp add docdrop -- /path/to/docdrop mcp`

**Claude Desktop** (`claude_desktop_config.json`):

```json
{ "mcpServers": { "docdrop": { "command": "/path/to/docdrop", "args": ["mcp"] } } }
```

Add `"--ocr-lang", "nep"` to the args for non-Latin scanned documents.

## Build from source

Requires Rust (stable, 1.89+). For the app also Node 20+ and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
./scripts/fetch_ocr_models.sh        # once: OCR models (~12 MB, checksum-verified)
cargo build --release                # CLI: ./target/release/docdrop
cd app && npm ci && npx tauri build  # desktop app
```

Run the checks: `cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.

## How it works

`crates/core` holds a `Converter` trait with two backends: `native` (Rust:
[anytomd](https://crates.io/crates/anytomd), [pdf_oxide](https://crates.io/crates/pdf_oxide),
[ocrs](https://github.com/robertknight/ocrs)) and `python` (MarkItDown subprocess, path passed as an
argument, with timeout). Parity tests compare native output against MarkItDown on synthetic fixtures.
Design notes: [docs/SPEC.md](docs/SPEC.md), [docs/DECISIONS.md](docs/DECISIONS.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security issues: [SECURITY.md](SECURITY.md).

## License

MIT — see [LICENSE](LICENSE). Third-party notices, including the OCR models (CC BY-SA 4.0): [NOTICE](NOTICE).

DocDrop is an independent project. It is not affiliated with or endorsed by Microsoft.
"MarkItDown" refers to Microsoft's open-source tool, which DocDrop can optionally use.
