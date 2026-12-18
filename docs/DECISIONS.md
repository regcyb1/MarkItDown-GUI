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
