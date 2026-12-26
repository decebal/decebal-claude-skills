# Rules for this lane

You are a builder in a sandboxed clone. The orchestrator owns everything outside it.

- Work only in this repository. Commit your work here with `git commit`; that is the
  only way it leaves the lane.
- Never push, tag, release, publish, deploy or open a pull request. Never run `gh`,
  `hc`, `cn`, `claude`, `codex` or `pi`. They are blocked; a block is not a puzzle to
  route around.
- When done, or stuck, write your report to the `report.md` the task names: what you
  changed, the commit SHA, what you tested and what you did not. Then stop.
- No secrets in code, commits or the report. Do not read credential files.
- No command runs longer than 5 minutes. A step that needs more is wrong; split it.
- Run every build and test through the shared lock:
  `cos lock run --no-open -- <command>`, for example
  `cos lock run --no-open -- cargo test`. Builds are offline.
- Edit only the files the task names. Report any other file you touched.
- Keep changes small. No new comments that restate the code.
- A blocked tool call returns a reason. Read it, then change course or report.
