# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T5.1 / T5.3 / T6.3 release pipeline, CI app job, README/CHANGELOG/CONTRIBUTING/SECURITY, templates (ADR-009)
**Round:** 1
**Verdict:** APPROVE

## Checks run

Reviewed `git diff main...task/T5-release` (2 commits). Rust code is unchanged apart from Cargo `repository`/`homepage` metadata.

| Check | Result |
|---|---|
| Root `cargo fmt --all -- --check` | PASS |
| Root `cargo clippy --workspace --all-targets -- -D warnings` | PASS, zero warnings |
| Root `cargo test --workspace` | PASS: 9 CLI, 56 core unit, 6 parity, 8 doc tests |
| YAML parse of `ci.yml`, `release.yml`, issue templates | PASS (ruby `YAML.load_file`) |
| README CLI table vs `docdrop --help` / `docdrop watch --help` | Match: `-o/--output`, `--stdout` (convert only), `--backend auto\|native\|python`, `--no-ocr` (both) |
| Personal-data scan of the diff (emails, names, local paths) | Clean. Only the public GitHub owner/repo in URLs |
| Running the workflows | Not possible here: no `gh`, no runners. The workflow review below is by reading only |

## Acceptance criteria

| Task | Assessment |
|---|---|
| T5.1 | Met by inspection. Tag `v*` → `tauri-action` (projectPath `app`, finds `@tauri-apps/cli` in `app/package.json`, `npm ci` against the committed lockfile) builds the Windows `.msi`/NSIS into a draft release |
| T5.3 | Met. `CHANGELOG.md` uses Keep a Changelog, and its 0.1.0 entries match shipped behaviour |
| T6.3 | Met by inspection. macOS arm64 + x86_64 (cross-target on the arm runner, with the rust target installed), Linux on ubuntu-22.04 with webkit2gtk-4.1, ayatana appindicator, rsvg and patchelf. `libxdo-dev` is not needed: `Cargo.lock` has no `libxdo` (tauri 2.13 builds muda with `gtk3` only) |

Other checks:
- **CLI packaging:** `models/*.onnx` is copied to `<archive>/models/`, next to `docdrop[.exe]`, which is exactly `exe_dir.join("models")` in `find_ocr_models`. The archive names match the README Install table. Windows uses `7z` (present on windows-latest).
- **Draft release:** `softprops/action-gh-release@v2` uploads to the same draft by `tag_name` after `needs: app`.
- **Permissions:** `permissions: contents: write` is enough for both actions.
- **Bundled models in the app:** `bundle.resources` resolves to `../../models` after `fetch_ocr_models.sh`, and since T7 round 2 the app passes `resource_dir()/models`, so the `.deb`/`.rpm`/AppImage find them.

## Findings

No blocking findings.

**1. SUGGESTION — `workflow_dispatch` makes a release named after the branch.** `.github/workflows/release.yml:7, 50, 87`
- Problem: a manual run sets `github.ref_name` to the branch (e.g. `main`). That makes a draft "DocDrop main" with tag `main` and assets `docdrop-main-…`.
- Failure: publishing that draft creates a tag `main`, and git then reports the ref `main` as ambiguous (branch and tag share the name).
- Fix: drop `workflow_dispatch`, or add a required `tag` input and use `${{ inputs.tag || github.ref_name }}`, or guard with `if: startsWith(github.ref, 'refs/tags/v')`.

**2. SUGGESTION — One failed app build skips every CLI archive.** `.github/workflows/release.yml:57`
- Problem: `needs: app` waits for all four app legs, and `fail-fast: false` does not change that. If any leg fails (e.g. the Linux AppImage step), the whole `cli` job is skipped.
- Failure: the release has no CLI archives at all, even though the CLI builds are independent.
- Fix: use `if: ${{ !cancelled() }}` on `cli` (softprops creates or finds the draft either way), or create the draft in a small first job that both `app` and `cli` depend on. The second option also removes any race between the four concurrent `tauri-action` legs creating the draft.

**3. SUGGESTION (unverified risk) — `shasum` on windows-latest.** `scripts/fetch_ocr_models.sh:10-11`, used by `ci.yml` (check + app jobs) and `release.yml`.
- Problem: I could not confirm whether `shasum`, a Perl script, is on `PATH` for a non-login `bash` (Git Bash) on windows-latest. `sha256sum` (coreutils) is certainly there.
- Failure: if it is missing, `shasum` exits 127 and the script reports "checksum mismatch" and fails every Windows job.
- Fix: before merging, check the latest Windows CI log for the `check` job (it has run this script since T7). Or harden it: `sum() { if command -v sha256sum >/dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }` and use `sum -c --status`.

## Scope and security check

- Unsigned builds are owner-accepted (ADR-009) and not a finding.
- The workflow runs only on tag push or manual dispatch. It does not run on `pull_request`, so the write token is never exposed to fork PRs.
- No secrets are used beyond `GITHUB_TOKEN`.
- SECURITY.md states the known no-timeout limitation honestly (T7.7).
- README, CHANGELOG and CONTRIBUTING claims (100 MB limit, zip-bomb checks, subprocess timeout, never overwrites input, no runtime network, `--no-ocr`, CLI archive layout) match the code.
- Issue templates warn against attaching personal data.
- TASKS changes: T5.1/T5.3/T6.3 marked `[r]`; T5.2 left open (screenshots); new T5.4 code signing. In scope.

## Summary

APPROVE. The release and CI workflows are correct by inspection, and the docs match actual behaviour. Three suggestions: guard against manual runs that use the branch name as the tag, stop one failed app build from skipping the CLI archives, and confirm or harden `shasum` on Windows. Only `docs/REVIEW.md` was modified by this review.
