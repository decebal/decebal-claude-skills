# The 5-minute rule

No shell command, gate, hook, script or CI step runs longer than 5 minutes. It
is a ceiling, not a target. A step that needs more is a bug in the step: a 20
minute step blocks the human, hides its own failure behind the wait and piles up
zombie processes on shared locks. Worked case:
`~/.claude/rules-reference/timeouts-clippy.md`.

## Enforcement

- Every gate runs under `timeout -k 15 300` via `gates/sh/hook-gate-lib.sh`, in
  both `pre-commit` and `pre-push`, capturing the gate's own exit status rather
  than a pipe's.
- `GATE_TIMEOUT` may be lowered and is clamped at 300 in code.
- A new script that shells out to a long command wraps it in `timeout 300`
  (`gtimeout` on macOS) and fails loudly on timeout.
- A command an agent runs is expected to finish inside 5 minutes; if it cannot,
  redesign it rather than background it and babysit.

## Making a step fit

First ask which phase still has the information the step reconstructs, and
whether it needs its current phase's machinery at all; moving a step to the
phase that already has the data beats a faster algorithm. Prove a moved phase
gives the same verdicts on a real corpus. Then split, cache, parallelize.

| Slow thing | Right fix |
|---|---|
| Cold container build | fix the remote builder (usually OOM), keep the cache mount warm |
| Full serial test suite in a hook | scope the hook to changed modules; CI shards the full suite |
| Long CI job | parallel shards, each under 5 minutes |
| A network wait that can hang | a shorter timeout plus a keepalive |
| Compile gate timing out | unify the build fingerprint (same features, targets, check-vs-build across gates) and add a compiler cache; a bare cold type-check measured 350s |
| Compile gate timing out with fingerprint unified and cache warm | count competing worktrees; keep them near `cores / 4` ([agent-parallelism.md](agent-parallelism.md)) |

Raising the limit is never the fix.
