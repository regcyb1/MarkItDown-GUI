# Contributing to DocDrop

Thanks for helping! Bug reports, fixtures and pull requests are welcome.

## Setup

```bash
./scripts/fetch_ocr_models.sh   # OCR models, once
cargo test --workspace
cd app && npm ci && npx tauri dev   # desktop app
```

## Before you open a pull request

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
(cd app/src-tauri && cargo clippy --all-targets -- -D warnings && cargo test)
(cd app && npm test)
```

All must pass with zero warnings. Please also:

- Keep one change per pull request, with tests for new or changed behaviour.
- In `crates/core`: no `unwrap()`/`expect()`/`panic!`; return errors (`thiserror`). Log with `tracing`.
- Respect the security rules in [AGENTS.md](AGENTS.md): input size limits, zip-bomb checks, no shell
  strings, no network at runtime.
- Fixtures must be synthetic or public. **Never add real personal data.** Generate them with
  `scripts/make_fixtures.py` and goldens with `scripts/make_golden.sh`.
- Add a line to `CHANGELOG.md` under *Unreleased*.
- Ask in an issue before adding a large dependency.

## Releasing (maintainers)

1. Update the version in `Cargo.toml`, `app/src-tauri/Cargo.toml`, `app/src-tauri/tauri.conf.json`
   and `app/package.json`; move *Unreleased* in `CHANGELOG.md` to the new version.
2. Commit, then `git tag vX.Y.Z && git push origin vX.Y.Z`.
3. The Release workflow builds installers and CLI archives into a **draft** release. Check it, then publish.
