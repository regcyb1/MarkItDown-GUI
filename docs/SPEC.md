# DocDrop — Product & Technical Spec

## 1. Goal

A local tool that converts documents into clean, LLM-friendly Markdown with one drag and drop.
It should be faster and easier than running Python commands, and work offline.

**Users:** teachers, staff and students who want to feed notes, slides, spreadsheets and PDFs to
AI tools (Claude, ChatGPT, local models) without copy-paste mess.

## 2. Scope

### In scope (v1)
- Drag-and-drop files or whole folders into a desktop window (Windows first, then macOS/Linux).
- Batch queue with per-file status (waiting / converting / done / failed).
- Markdown preview (rendered + raw), copy to clipboard, save `.md` next to the original or to a chosen folder.
- CLI: `docdrop file.docx`, `docdrop folder/ -o out/`, `--backend native|python|auto`.
- Formats: DOCX, PPTX, XLSX, XLS, CSV, JSON, HTML, TXT (native); PDF via the Python backend.
- Watch-folder mode: anything dropped into a chosen folder is converted automatically.

### Later (v2+)
- MCP server mode so Claude Desktop / Claude Code / Codex can call `convert_to_markdown`
  (Rust MCP SDK: `rmcp`).
- Native PDF converter (only if parity is acceptable — PDF is the hardest format).
- Optional LLM image descriptions, OCR.

### Out of scope
- Cloud hosting, user accounts, uploading files to any server.
- Editing documents. Converting *from* Markdown back to Office formats.

## 3. Architecture

```
            ┌──────────────┐     ┌──────────────┐
            │  Tauri UI    │     │   CLI (clap) │
            └──────┬───────┘     └──────┬───────┘
                   └─────────┬──────────┘
                      docdrop-core
            ┌───────────────────────────────┐
            │ detect_format(bytes, ext)     │
            │ Router (auto/native/python)   │
            │ trait Converter               │
            │   ├─ NativeBackend (Rust)     │
            │   └─ PythonBackend (markitdown│
            │        CLI subprocess)        │
            └───────────────────────────────┘
```

### Core API (target shape — agents may refine, record changes in DECISIONS.md)

```rust
pub enum Format { Docx, Pptx, Xlsx, Xls, Csv, Json, Html, Txt, Pdf, Unknown }

pub enum BackendChoice { Auto, Native, Python }

pub struct ConvertOptions {
    pub backend: BackendChoice,
    pub max_input_bytes: u64,      // default 100 MB
    pub timeout_secs: u64,         // default 120 (python backend)
}

pub struct ConvertResult {
    pub markdown: String,
    pub title: Option<String>,
    pub format: Format,
    pub backend_used: &'static str,   // "native" | "python"
    pub warnings: Vec<String>,
}

pub trait Converter: Send + Sync {
    fn name(&self) -> &'static str;
    fn supports(&self, format: Format) -> bool;
    fn convert(&self, input: &[u8], format: Format, opts: &ConvertOptions)
        -> Result<ConvertResult, ConvertError>;
}

pub fn convert_file(path: &Path, opts: &ConvertOptions) -> Result<ConvertResult, ConvertError>;
pub fn convert_bytes(bytes: &[u8], hint_ext: Option<&str>, opts: &ConvertOptions)
    -> Result<ConvertResult, ConvertError>;
```

### Python backend
- Detect `markitdown` on PATH at startup; expose `python_backend_available() -> bool`.
- Run `markitdown <path>` as a subprocess (no shell), capture stdout as the Markdown, enforce timeout.
- If not installed: return `ConvertError::BackendUnavailable` with a friendly install hint
  (`pip install 'markitdown[all]'`).

### Native backend
- Start by wrapping the `anytomd` crate (pure Rust; DOCX/PPTX/XLSX/XLS/CSV/JSON/HTML).
- Keep the wrapper thin, so the underlying crate can be swapped (`markitdown`, `markdownify`, or our own code).

## 4. Parity testing (how we decide native is "good enough")

- `fixtures/<format>/` holds small synthetic sample files.
- `fixtures/golden/` holds Markdown produced by **Python MarkItDown** (the reference).
  Script: `scripts/make_golden.sh` regenerates it.
- Test computes a similarity score (normalised whitespace; e.g. line-based diff ratio) between
  native output and golden output, and checks structure: same number of headings, tables, list items.
- A format may default to `native` only if every fixture scores ≥ 0.90 and structure checks pass.
  Record the switch in DECISIONS.md.

## 5. UI requirements (Tauri 2)

- Single window: drop zone → queue list → preview pane.
- Buttons: Add files, Add folder, Convert all, Copy, Save, Save all, Clear.
- Settings: output folder (same as source / custom), backend (Auto/Native/Python), watch folder on/off.
- Shows which backend converted each file and any warnings.
- Python backend missing → clear banner with install instructions, native formats still work.
- Keyboard: Ctrl+V pastes a file path or URL; Ctrl+C copies current Markdown.
- Accessible: visible focus, labels on buttons, works at 125–150% Windows scaling.

## 6. Non-functional

- Converting a 20-page DOCX natively: < 1 s on a normal laptop.
- App installer: target < 20 MB without Python.
- No network calls except converting a URL the user typed.
- Clear error messages a non-programmer understands.

## 7. Licensing

- Our code: MIT (or the owner's choice; set in LICENSE).
- `NOTICE` lists Microsoft MarkItDown (MIT) and each Rust crate whose license requires attribution.
- Product name and branding must not imply Microsoft sponsorship.
