---
name: systematic-debugging
description: Diagnose a failure from evidence before fixing it — reproduce, find the root cause, fix it, confirm the fix at the artifact. Use when the user says "debug this", "why is this failing", "investigate the error", "find the bug", "troubleshoot", or "diagnose", or reports something broken, throwing, failing, or behaving unexpectedly. Links reference guides for logs, network, state, and environment.
---

# Systematic Debugging

**Goal:** a named root cause backed by evidence, a minimal fix at that cause, and
the original repro passing. A fix proposed before the cause is named is a guess,
and stacked guesses are how a five-minute regression becomes a four-hour session.

The repo rules this skill applies:
[debugging-discipline.md](../../rules/debugging-discipline.md) and
[evidence-discipline.md](../../rules/evidence-discipline.md).

## Done when

- The symptom is reproduced, with the exact inputs, flags and environment, and
  written in one sentence, symptom first (what the next session will search for).
- The root cause is stated as a cause, not a symptom: "the retry loop re-creates
  the client each iteration, dropping the pool", not "requests are slow".
- The fix changes that cause, not a downstream mask (a `.to_lowercase()` hiding a
  bad value is a mask; the value's source is the fix site), and carries no
  unrelated refactor.
- The original repro passes, neighbouring tests still pass, and a regression
  test fails without the fix where the surface supports one.

## What makes diagnosis fast

- **Cheap signals first.** Is it up (health endpoint, `pgrep -x`, port, last
  deploy)? What does the actual error, status or exit code say? Did it work before
  (`git log --oneline -10` on the surface, recent deploys, config)? Deep trace
  work pays only once one of these points at a layer.
- **Read the real error**, not what a function's name suggests.
- **Instrument instead of theorizing.** Add the log line that captures the event
  chain (flags, target, payload, timestamps), run it, read it.
- **Experiments that discriminate.** When several causes fit, run the test whose
  result differs between them, changing one variable at a time.
- **Confirm which condition failed.** A refusal covering
  `allowed = feature_on && domain_permitted` says nothing about which conjunct is
  false; read the state of each.
- **The regression commit.** If it worked before, `git show <hash> -- <file>` on
  the commits that touched the surface usually holds the cause.
- **Undo a failed fix before the next one.** Reverse your own edit with the edit
  tool (or `git diff` to see it); never `git checkout -- <file>` over uncommitted
  work ([git-discipline.md](../../rules/git-discipline.md)).

## Reference guides by layer

- logs and error output → [references/log-analysis.md](references/log-analysis.md)
- HTTP / WebSocket / gRPC / connection failures → [references/network-debugging.md](references/network-debugging.md)
- stale frontend state, DB reads, cache → [references/state-debugging.md](references/state-debugging.md)
- env vars, secrets, TLS, DNS, PATH → [references/environment-debugging.md](references/environment-debugging.md)
