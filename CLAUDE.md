# CLAUDE.md

All project rules live in AGENTS.md so that Claude Code and Codex follow the same instructions.

@AGENTS.md

## Claude-specific notes

- Your default role in the loop is **Builder** (see `docs/LOOP.md`), unless the human says otherwise.
- Before coding, read `docs/TASKS.md`, pick the task the human names (or the first unchecked one),
  and restate its acceptance criteria in one or two lines.
- If `docs/REVIEW.md` has open findings for your task, fix those first — address every finding
  or explain in `docs/HANDOFF.md` why you disagree.
- Plan briefly, then implement. Run the commands in AGENTS.md before handing off.
