# Recover after a crash

After a machine crash, a forced quit or an hc core restart without handoff,
named terminals often come back as bare shells (`agent: zsh`, no status) and the
sessions in them are gone. Work on disk and on the remote survives. Recover in
this order.

## 1. Find the sessions

Claude Code keeps one transcript per session in
`~/.claude/projects/<cwd with / replaced by ->/<session-id>.jsonl`.

- List them by modification time. Large files last written just before the
  crash are the orchestrating sessions; small ones are usually hook or helper
  runs.
- For each candidate, read its first user prompt and its last assistant text
  (`jq` over the JSONL). The first prompt names its role ("Read
  `<handoff>-conductor.md` and follow it"), the last text names where it
  stopped and what it was waiting on.
- Read `permissionMode` from the transcript lines: resume in the same mode.

Start from `~/.local/state/hc-orchestrate/*/roster.md`: each batch lists its
sessions with name, terminal id, role and worktree, and the briefs beside it
are what a restarted session reads.

## 2. Map sessions to terminals

`hc ls` lists live terminals with `name` and `where`. Conductors launched with
`--name <flow>-conductor` keep their name and tab across a core restart; match
each session to its terminal by role. A terminal with `agent: claude-code` and a
status is still running: leave it.

## 3. Check what is at risk before resuming

- Each worktree: `git -C <wt> status --porcelain`. Uncommitted work belongs to
  the session that owned it; do not touch it.
- Each branch: `git ls-remote origin <branch>` against what the session last
  reported pushing.
- Locks: a build lock left by a dead holder is reclaimed by `cos lock run`;
  a hand-rolled lock directory needs its holder PID checked before removal.

## 4. Resume or restart

| Situation | Do |
|---|---|
| Session had context worth keeping (a conductor mid-flow) | `hc send <t> "claude --resume <session-id> --permission-mode <mode>"` into its shell |
| Session was a short lane whose brief file says everything | start it fresh in its worktree with the same brief |
| Terminal lost entirely | `hc run --bg --no-parent --outlive-parent --name <same name> ... claude --resume <id> ...` |
| Terminal kept (`hc get` shows `keep: true`) and its program reported a resume command | `hc keep` already restarted it; check before sending anything |
| A pi lane's terminal is gone (label `harness=pi-*`) | `hc rm <lane>`, then `hc-route launch --decision-id <id> --resume`: same lane directory and session, fresh guard nonce. Never `hc keep` a pi lane |
| A pi lane stopped on its provider's limit | `hc-route collect`, then `hc-route outcome --decision-id <id> --result failed --hit-quota`, then `advise` again with the same flags |
| A private pi lane with `ollama` down | ask the owner; never relaunch it on a remote provider or Claude |

Wait for each to load (`hc read <t> --lines 0`), then send one message:

```
Machine crashed; you were resumed. <What changed while you were down.>
<Owner decisions you had asked for, dated.> <What to do next or wait on.>
```

Resumed sessions report background tasks and agents that "didn't finish before
the previous session ended". They are not restarted on their own: tell each
session which ones to relaunch (review rounds, monitors, watches).

## 5. Re-ask dropped questions

A question dialog open at the crash is gone, and the owner's answer with it.
Collect every open question from the last assistant turns and ask the owner once,
then relay each answer to its session.

## 6. Ripple

Check cross-flow state that moved while sessions were down: a shared branch
collapsed or force-pushed, a PR merged. Tell every stacked flow its new base.
