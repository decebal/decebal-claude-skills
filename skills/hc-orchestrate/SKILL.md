---
name: hc-orchestrate
description: Run several Claude Code (or Codex) sessions at once through herdr-core (`hc`) and the Herdr window, and keep them recoverable. Use when a session starts its own sub-sessions in hc terminals, conducts parallel lanes or multi-step flows, relays the owner's decisions to children, watches children for blocked/done, shares a build lock or disk between them, or recovers sessions after a crash or restart. Triggers on: spawn agents in herdr, hc run claude, lanes, conductor, supervisor, orchestrate sessions, sub-sessions, child terminals, recover sessions, resume after crash, herdr tabs, hc send, hc wait.
---

# hc orchestration

`hc --skill` is the command manual. This skill is the operating model on top of
it: who owns which terminal, how work is handed down, how results come back,
and how the whole tree survives a crash.

## Invariants

1. **Every terminal has an owner that outlives it or hands it on.** A child
   started without `--outlive-parent` dies with its parent; one started with it
   must be named, labelled and cleaned up by someone. An unlabelled survivor is a
   leak nobody counts.
2. **A child's report is a claim.** Read the artifact it names (the remote ref,
   the file, the test output) before repeating it to the owner.
3. **A permission prompt belongs to the owner.** Never `hc send --force` or
   `hc keys` an answer into a child's permission dialog. Read the screen, ask the
   owner, then press the key they chose. Answering a child's *question* dialog
   with the owner's recorded decision is fine.
4. **One compile on the machine at a time.** Children share CPU, disk and
   package-manager locks. Every build runs under one lock (see
   `references/contention.md`).
5. **The task goes in the launch.** Put the first task in `hc run`, not in a
   later `send`: a send to a booting agent can be dropped. Check
   `first_message.sent` before assuming it arrived.
6. **One wait per tool call.** Your messages arrive only after the tool call
   ends. A loop of waits hides every report until it finishes.

## Pick the shape

| Shape | Depth | Use when | Reference |
|---|---|---|---|
| **Lanes** | parent → children | N independent items (PRs, beads, files), each a worktree; the parent judges and merges | `references/lanes.md` |
| **Flows** | supervisor → conductors → reviewers/builders | a few long multi-step flows (design, review rounds, build, ship) that each need their own conductor and survive the supervisor | `references/flows.md` |

Default to lanes. Reach for flows only when a child must itself start children
(review rounds, builders) and must keep running if the parent ends.

Every child, in either shape, follows `references/child.md`. Paste its contract
into the brief, or tell the child to read this skill's `references/child.md`.

## Spawn

```sh
# lane: dies with nothing, reports to you, grouped for listing and cleanup
hc run --bg --outlive-parent --name <item> --label group=<batch> \
  --cwd <worktree> claude --permission-mode <mode> \
  "Read <brief-path> and do the item named <item>. Report with hc send $HC_TERMINAL_ID when done or stuck."

# conductor: detached from you, survives you, placed in its own Herdr tab
hc run --bg --no-parent --outlive-parent --name <flow>-conductor \
  --label flow=<flow> --cwd <repo> claude --permission-mode <mode> \
  "Read <handoff-file> and follow it exactly. It is your task from the session that started this flow."
```

- **Brief in a file, task in the launch line.** The file carries scope, owned
  files, siblings' files, gates, the report format and the stop conditions; the
  launch line names the file and the child's item.
- **Name the scope exactly.** Which worktree, which files it owns, which its
  siblings own, what it must not touch (other branches, `main`, the tracker).
- **Same permission mode as yours**, unless the owner chose otherwise.
- **Check one boots before launching the rest** of a batch: `hc get <name>` shows
  `first_message`; `hc read <name> --lines 0` shows the screen.

## Watch

- Lanes: `hc wait --children any` (next child's news) or `--children all`; a
  `timeout` return is a check-in, not a failure.
- Flows: the conductors are not your children (`--no-parent`), so
  `--children` does not see them. Watch by label under a Monitor:
  `cos hc watch --label flow=<flow>` prints one line per transition to
  blocked, error, done or finished and reconnects when the core restarts.
  Without `cos`, `hc events --label flow=<flow>` streams every change of
  those terminals; filter it yourself.
- Spot-check with `hc read <t> --lines 0` (screen only). Never infer status from
  screen text; `hc get <t>` has the status the program reported.
- A child `blocked` needs a person: read its screen and ask the owner (invariant 3).

## Talk

- **Prefix what you send** with who you are: `"From <name>: ..."`. Children see
  `<hc from="t7 name">` on your messages; the prefix survives relays.
- **Relay owner decisions verbatim, dated**, with the question they answer:
  `"Owner decision (2026-12-06): round-2 nit -> record at Reflect."`
- **Broadcast tokens** for shared state, one word the child can act on:
  `DISK STOP` / `DISK OK`, `GATES GO <head>`, `LOCK FREE`.
- **Your own question dialog swallows incoming sends.** A child's report typed
  into your open AskUserQuestion answers it. Batch owner questions and ask them
  when no child is mid-report, or ask the owner from a terminal no child reports to.

## Finish

Once a child's result is accepted: `hc kill <t>`, then `hc rm <t>`. Clean only
what you started (`hc ls --label group=<batch>`). Remove its worktree and build
directory after its push is verified on the remote, never before.

## Recover

A crash or restart leaves named terminals as bare shells and sessions
unresumed. `references/recover.md` maps transcripts to terminals, resumes or
restarts each, and re-briefs it.

## With chief-of-staff

`cos agents spawn` hires a sandboxed agent into a `cos-<id>` terminal and
follows, nudges and judges it; use it for bounded work that needs no network,
push or tracker writes. Use a plain `hc run` for an interactive conductor that
does. `cos hc watch` and `cos lock run` are the watcher and the lock both
shapes use.
