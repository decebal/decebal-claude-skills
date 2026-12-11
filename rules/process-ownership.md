# Process ownership — every child has a parent that reaps it

Portable. No stack assumptions beyond a POSIX process table. Incidents:
`~/.claude/rules-reference/process-ownership-incidents.md`.

A process you spawn is owned, for its whole life, by something that outlives it
and reaps it. When the owner dies first the child reparents to PID 1 and runs on
uncounted; a machine reported idle once sat at load 92 on 12 cores from two such
leaks. Name this invariant in the fix, or the next door re-opens it.

## Spawning

- The code that owns the deadline holds the child handle, polls it and kills
  it. A thread blocked in `wait()` cannot enforce a deadline.
- Kill, then wait. `kill()` alone leaves a zombie.
- One deadline for the whole operation, shared by retries.
- A spawn on a per-render, per-event or per-keystroke path is bounded, cached
  with a TTL, serves stale on timeout and is reaped; otherwise firings overlap
  without limit.
- Read the file instead of spawning the tool where you can (`.git/HEAD`, not
  `git rev-parse`).

## Detecting and killing

- Orphans are invisible to job lists. Sweep PPID-1 processes of known leakers
  at session start and read load vs cores, `%idle` and elapsed days. Count with
  `pgrep -x <name> | wc -l`, never grep.
- Match a kill on something only the orphan carries (its binary, its private
  profile dir), never the shared app name.
- Never kill a build, a gate or another session's work to reclaim CPU.

## Enforcement

Ship the fix and verify the installed artifact, not the source: `cargo install`
skips a build when the version string did not change. A new spawn on a render,
hook, keystroke or poll path is a review trigger; the diff shows its budget,
TTL and reap.
