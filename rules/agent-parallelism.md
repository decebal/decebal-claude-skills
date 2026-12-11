# Agent parallelism

When splitting work across concurrent agents pays, and how to do it without
paying more in merge and contention than it wins. Measurements:
`~/.claude/rules-reference/agent-parallelism-measurements.md`.

## When delegation is worthwhile

An agent run costs sequential model round-trips, so size work in files touched.

- Under ~40 files, or one coherent change: do it in one session. Splitting
  costs more in merge than it saves.
- Over ~40 files: split by disjoint file sets (package, directory, layer), one
  worktree each. Two agents editing one file trade latency for a conflict the
  orchestrator resolves.
- Independent work, or a side task that should not block the user: delegate it
  so the user's next request never queues behind a running agent.
- A read-only lookup across many files: a subagent keeps the file dumps out of
  the main context.
- Split by the context each part needs, not by fixed roles. A tester, scout or
  final reviewer is worth a session only when that part needs its own context.
- A mechanical transform with no per-site judgement is a script, not an agent.

## Mechanics

- One detached worktree per agent (`git worktree add --detach <path> <tip>`)
  with its own dependency install and build dir.
- Each agent ends with one commit on its detached HEAD; the orchestrator
  cherry-picks and resolves conflicts once.
- Tell each agent which files it owns and which its siblings own, and ask for
  every file it touched outside its lane.
- Re-run the full gates on the combined tree: separately green slices can be red
  together.
- Hold a PR's merge until every slice running against its branch is in, or the
  branch dies under them.
- Decide verification depth (screenshots, both themes, built artifact) before
  starting and state the trade; it is about a third of each run.

## Builds do not parallelize

Do not start two builds of your own at once, and an orchestrator does not let
its children build concurrently past `cores / 4`. A worktree removes the lock
contention, not the CPU contention; load 136 on 12 cores failed every gate at
once. Other sessions' builds do not block yours: on a shared machine the
compiler count rarely reaches zero, so run your scoped tests under the 5-minute
cap. When a gate times out, count compilers first (`pgrep -x rustc | wc -l`;
processes, never grep matches) before blaming the diff. Package-manager caches are one machine-wide lock;
`lsof <cache-lock-path>` names the holder. Never build in the tree you are about
to push from.

## Seed a new worktree before an agent runs in it

A fresh worktree lacks everything gitignored (dependency installs, fetched
binaries, prebuilt `dist/`, a warm build dir), and each gap surfaces at push
time. Seed with a script that verifies each step on disk and exits non-zero when
the worktree is not ready. On APFS, clone the build dir with `cp -Rc`: a cold
build dir is why the first gate times out.

## Clean up, and do not trust `du`

Once work is pushed and `git ls-remote` confirms it, remove the worktree and its
build dir. A clonefile-seeded build dir shares most blocks with its source, so
`du` overstates what deleting it frees; check `df` before and after. Never clean
a worktree that is not yours (`git -C <path> status --porcelain` first).
[`target-gc`](https://github.com/decebal/target-gc) evicts idle Cargo build dirs.
