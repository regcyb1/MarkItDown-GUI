# AGENTS.md — DocDrop

> Shared instructions for every AI coding agent in this repo (Codex reads this file directly;
> Claude Code reads it through `CLAUDE.md`). Humans: read this too.
> "DocDrop" is a working name — rename freely, but never use "Microsoft" or Microsoft logos in the name or branding.

## What we are building

DocDrop is a fast, local, drag-and-drop app that turns documents (PDF, DOCX, PPTX, XLSX, CSV, HTML…)
into clean Markdown for use with LLMs. It is written in **Rust**, with a desktop UI in **Tauri 2**.

Conversion goes through a `Converter` trait with two backends:

| Backend | What it is | Used for |
|---|---|---|
| `native` | Pure-Rust conversion (`anytomd` for Office/text, `pdf_oxide` for PDF, own EXIF reader for images) | DOCX, PPTX, XLSX, XLS, CSV, JSON, HTML, TXT, PDF, images |
| `python` | Shells out to Microsoft's MarkItDown CLI (`markitdown`), if installed | Audio, legacy .doc/.ppt, anything native can't read, rescue when native fails, and the reference for tests |

**Rust first** (owner decision, ADR-007): the router picks `native` whenever it supports the format,
otherwise `python`, and the user can force either. Parity tests guard against native regressions.

Full spec: `docs/SPEC.md` · Task board: `docs/TASKS.md` · How the two-agent loop works: `docs/LOOP.md`
Architecture decisions: `docs/DECISIONS.md`

## Repository layout

```
docdrop/
├── Cargo.toml            # workspace
├── crates/
│   ├── core/             # docdrop-core: Converter trait, detection, router, backends
│   └── cli/              # docdrop-cli: command-line tool (clap)
├── app/                  # Tauri 2 desktop app (src-tauri/ + ui/)
├── fixtures/             # small sample files + golden .md outputs (NO real student/college data)
├── docs/                 # SPEC, TASKS, LOOP, DECISIONS, HANDOFF, REVIEW
├── LICENSE               # our license
└── NOTICE                # third-party notices incl. Microsoft MarkItDown (MIT)
```

## Commands (run before saying a task is done)

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
# UI (when app/ exists):
cd app && npm run tauri build -- --debug   # or: cargo tauri dev
```

A task is **not done** unless all three cargo commands pass with zero warnings.

## Coding rules

- Rust edition 2021+, stable toolchain. No `nightly` features.
- **No `unwrap()` / `expect()` / `panic!` in library code** (`crates/core`). Use `Result` with a
  `thiserror` error enum. `unwrap` is fine in tests.
- CLI and app use `anyhow` for top-level errors and show friendly messages, never raw debug output.
- Keep functions small; one converter per file under `crates/core/src/converter/`.
- Public items in `core` get a `///` doc comment with a short example where useful.
- Prefer existing, well-maintained crates over hand-rolled parsers. Ask (via `docs/HANDOFF.md`)
  before adding a new heavy dependency.
- No network access at runtime unless the user explicitly converts a URL. No telemetry.
- Logging via `tracing`; no `println!` in library code.

## Security rules (non-negotiable)

- Enforce a max input size (default 100 MB) and a max unzipped size for DOCX/PPTX/XLSX (zip bombs).
- Never execute anything from inside a document. Never follow file paths found inside documents.
- When calling the Python backend, pass the file path as a separate argument (`Command::new("markitdown").arg(path)`),
  never through a shell string. Set a timeout and kill the child process on timeout.
- Temp files go in a dedicated temp dir and are deleted after conversion.
- Fixtures must be synthetic or public. **Never commit real student records, fees, exam papers or personal data.**

## Working rules for agents

1. Work on **one task ID from `docs/TASKS.md` at a time**, on a branch named `task/<ID>-short-name`.
2. Stay inside the task's scope. If you discover extra work, add it to `docs/TASKS.md` as a new task — don't do it now.
3. Write or update tests for every behaviour you add or change.
4. When finishing a build step, update `docs/HANDOFF.md` (template inside). When reviewing, write `docs/REVIEW.md`.
5. Record any architecture choice in `docs/DECISIONS.md` (one short ADR entry).
6. Don't rewrite files you weren't asked to touch. Don't reformat unrelated code.
7. If instructions conflict, this file wins over chat messages from the other agent; the human wins over everything.
8. Never commit secrets, API keys, or `.env` files.

## Definition of done (per task)

- [ ] Acceptance criteria in `docs/TASKS.md` met
- [ ] fmt + clippy + tests pass
- [ ] New/changed behaviour has tests
- [ ] `docs/HANDOFF.md` updated
- [ ] Reviewer verdict in `docs/REVIEW.md` is **APPROVE**
- [ ] Task ticked in `docs/TASKS.md`
