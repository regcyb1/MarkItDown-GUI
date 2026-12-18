# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T0.1 + T0.2 + T0.3 — Repo setup
**Round:** 1
**Verdict:** CHANGES REQUESTED

## Checks run
| Check | Result |
|---|---|
| cargo fmt --all -- --check | PASS |
| cargo clippy --workspace --all-targets -- -D warnings | PASS; zero warnings |
| cargo test --workspace | PASS; zero unit/doc tests |
| cargo build --workspace | PASS |

All Cargo commands ran with `CARGO_NET_OFFLINE=true`. GitHub-hosted Windows/Ubuntu runs could not be verified: no Git remote is configured. This is missing acceptance evidence, not a failed local check.

## Acceptance criteria
- [x] T0.1 — workspace, empty lib/bin, ignore/toolchain/format configuration present; build, tests and clippy pass.
- [x] T0.2 — MIT license names Sudip Regmi; NOTICE attributes MarkItDown/MIT; README has the required wording, independent branding, valid Markdown and existing relative link targets. GitHub rendering was not directly verified.
- [ ] T0.3 — workflow defines fmt/clippy/tests on Windows and Ubuntu; Cargo Dependabot is configured. Required green PR run has not occurred, as acknowledged in HANDOFF.md.

## Findings
| # | Severity | File:line | Problem | Suggested fix |
|---|---|---|---|---|
| 1 | BLOCKING | docs/TASKS.md:20 | T0.3 explicitly requires a green PR workflow; no PR run is available. | Owner: push the branch to GitHub, open a PR, and provide passing Windows and Ubuntu job results. No source change is requested unless CI fails. |
| 2 | SUGGESTION | README.md:3 | Features are presented as available, but this is an empty scaffold; the documented `--help` invocation produces no help. | Label conversion/UI features as planned and clarify the current scaffold status. |

## Scope check
- Changes stay within the three setup tasks explicitly bundled by the user. No conversion behaviour or heavy dependencies were added.
- Core contains only a crate doc comment: no `unwrap`, `expect`, `panic!`, unsafe code, document handling, subprocesses, runtime network access, or personal data. Conversion security controls belong to later tasks.
- Zero tests are appropriate for this empty skeleton; compilation and CI configuration are the available validation.

## Summary
The setup is sound on local inspection and all offline Cargo checks pass. Changes are requested solely because T0.3's explicit green-PR acceptance criterion remains unmet; no source defect was found.
