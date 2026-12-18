# Review (Reviewer → Builder)

> Reviewer writes this. Reviewer never edits source files. Reset to this template after merge.

**Task:** T_._ — <name>
**Round:** 1
**Verdict:** APPROVE | CHANGES REQUESTED

## Checks run
| Check | Result |
|---|---|
| cargo fmt --check |  |
| cargo clippy -D warnings |  |
| cargo test |  |

## Acceptance criteria
- [ ] <criterion from TASKS.md> — met / not met (why)

## Findings
| # | Severity | File:line | Problem | Suggested fix |
|---|---|---|---|---|
| 1 | BLOCKING / SUGGESTION / NIT |  |  |  |

Severity guide:
- **BLOCKING** — bug, failing check, security rule broken, acceptance criterion unmet.
- **SUGGESTION** — would clearly improve the code; builder may decline with a reason.
- **NIT** — style or naming; optional.

## Scope check
- Anything done outside the task? 

## Summary
<two or three sentences>
