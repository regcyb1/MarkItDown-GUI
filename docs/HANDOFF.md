# Handoff (Builder → Reviewer)

> Builder fills this in at the end of each round. Reset to this template after the task is merged.

**Task:** T0.1 + T0.2 + T0.3 — Repo setup (bundled: all tiny, no code)
**Branch:** task/T0-repo-setup
**Round:** 1

## What I changed
- Cargo workspace: `crates/core` (lib `docdrop-core`), `crates/cli` (bin `docdrop`), shared `[workspace.package]`.
- `.gitignore`, `rust-toolchain.toml` (stable + rustfmt/clippy), `rustfmt.toml`.
- `LICENSE` (MIT, Sudip Regmi), `NOTICE` (MarkItDown MIT + non-affiliation + anytomd Apache-2.0), `README.md`.
- `.github/workflows/ci.yml` (fmt/clippy/test on ubuntu + windows), `.github/dependabot.yml` (cargo + actions).

## How to test it
```bash
cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

## Checks
- [x] cargo fmt
- [x] cargo clippy -D warnings
- [x] cargo test

## Decisions / assumptions
- Bundled three Phase-0 tasks in one branch: none contain logic.
- `rust-version = 1.89` because `anytomd` (T1.4) needs it.

## Known gaps / follow-up tasks added to TASKS.md
- T0.3 "workflow green on a PR" cannot be verified: no GitHub remote yet. Human must push.
