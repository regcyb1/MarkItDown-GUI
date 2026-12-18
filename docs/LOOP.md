# The Claude ↔ Codex Loop

Two agents, one repo, clear roles. The files in `docs/` are how they talk to each other,
so neither agent needs to remember the other's chat.

```
  you pick a task in TASKS.md
            │
            ▼
   ┌──────────────────┐   writes code + tests + HANDOFF.md
   │ BUILDER (Claude) │──────────────────────────────┐
   └──────────────────┘                              ▼
            ▲                               ┌───────────────────┐
            │  REVIEW.md: CHANGES REQUESTED │ REVIEWER (Codex)  │
            └───────────────────────────────│ reads diff, runs  │
                                            │ tests, writes     │
                                            │ REVIEW.md         │
                                            └─────────┬─────────┘
                                                      │ APPROVE
                                                      ▼
                                     you merge, tick the task, next task
```

You can swap roles at any time (Codex builds, Claude reviews). Swapping roles every few tasks is good:
a second model catches different mistakes.

## Rules

1. **One task per loop**, one branch per task: `task/T1.2-format-detection`.
2. **The reviewer does not edit code.** It only writes `docs/REVIEW.md`. (Prevents both agents fighting over the same files.)
3. **Max 3 review rounds.** If round 3 still has blocking findings, stop and decide yourself.
4. **You merge.** Neither agent merges to `main` or pushes tags.
5. Commit after each builder round, so every review sees a clean diff:
   `git add -A && git commit -m "T1.2: format detection (round 1)"`.

## Step by step in VS Code

Setup once: install the Claude Code extension and the Codex extension (or use both CLIs in two terminals),
open the repo folder, make sure both see `AGENTS.md` / `CLAUDE.md`.

### 1 — Start a task (you)
```bash
git checkout main && git pull
git checkout -b task/T1.2-format-detection
```

### 2 — Build (paste into Claude Code)
```
You are the Builder. Do task T1.2 from docs/TASKS.md.
Follow AGENTS.md exactly. Mark the task [~] when you start.
When done: run fmt, clippy and tests, fill in docs/HANDOFF.md, mark the task [r], and stop.
Do not start any other task.
```
Then commit.

### 3 — Review (paste into Codex)
```
You are the Reviewer for task T1.2. Do NOT modify any source files.
Read AGENTS.md, docs/SPEC.md, the task in docs/TASKS.md, and docs/HANDOFF.md.
Review the diff with: git diff main...HEAD
Run: cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
Check: acceptance criteria, correctness, edge cases, security rules, error handling (no unwrap in core),
test quality, scope creep.
Write your result to docs/REVIEW.md using its template. Verdict must be APPROVE or CHANGES REQUESTED.
Only mark something BLOCKING if it is a real bug, a failing check, a security issue, or an unmet acceptance criterion.
```

### 4 — Fix (paste into Claude Code, if changes requested)
```
Read docs/REVIEW.md. Fix every BLOCKING finding. For each SUGGESTION, either fix it or
explain in docs/HANDOFF.md why not. Re-run all checks, update HANDOFF.md (round N+1), and stop.
```
Commit, then go back to step 3.

### 5 — Finish (you)
When REVIEW.md says APPROVE:
```bash
git checkout main && git merge --no-ff task/T1.2-format-detection
```
Tick the task `[x]` in TASKS.md, clear HANDOFF.md and REVIEW.md back to their templates, and pick the next task.

## Tips

- Keep tasks small (roughly an hour of work each). If a task balloons, split it in TASKS.md.
- If an agent keeps making the same mistake, add a rule to AGENTS.md — both agents read it every time.
- When the agents disagree, look at the test: whoever has a failing test showing the problem wins.
- Big design questions (e.g. "should PDF go native?") belong in DECISIONS.md, decided by you.
