# Lanes: one parent, N children

The parent owns a batch of independent items. Each child owns one item, in its
own worktree, and reports to the parent. Children never start terminals.

## Set up

1. **One worktree per child**, detached or on the item's branch. Seed it before
   the child starts (dependencies, build directory clone); a child that discovers
   a missing install at push time has wasted its run.
2. **One brief file for the batch**
   (`~/.local/state/hc-orchestrate/<batch>/brief.md`, template in
   `references/environment.md`) plus one short file per lane. The brief holds:
   - the outcome and the done-when for one item;
   - the files each child owns and the files its siblings own;
   - gates to run and the build lock to run them under;
   - the report format (`references/child.md`);
   - stop conditions: no push without `GATES GO`, no new terminals, no tracker
     writes unless stated.
3. **Label the batch**: `--label group=<batch>`. Listing, broadcasting and
   cleanup all go through the label.

## Launch

```sh
hc run --bg --outlive-parent --name <item> --label group=<batch> \
  --cwd <worktree> claude --permission-mode <mode> \
  "Read <brief> and do the item named <item>. Your session name is <item>. Report with hc send $HC_TERMINAL_ID when done or stuck."
```

`--outlive-parent` keeps a lane alive if the parent crashes; the label is how a
recovered parent finds it again. Without it the lane dies with the parent, which
is right only for short read-only children (a review template).

Launch one, confirm it booted (`hc get <item>` → `first_message.sent: true`,
`hc read <item> --lines 0`), then launch the rest. Keep 4 live at most, with
compiling lanes at or under `cores / 4`; queue the rest in `roster.md` and
start the next one as each lane is verified and removed.

With 2 or 3 items, a read-only reviewer can fill a slot (`--label role=reviewer`,
no worktree of its own). It reviews once, when every lane is in: send it
`REVIEW <batch>` with each lane's head SHA.

## Run the loop

```sh
hc wait --children any --timeout 600
```

One wait per tool call. On return:

- `reason: message` — end the call; the report is your next input.
- `reason: timeout` — check-in. `hc ls --label group=<batch>` for status.
- a child `blocked` — read its screen; a permission prompt goes to the owner.
- a child `error` or exited without a DONE — read its screen, decide: resend,
  restart in the same worktree, or drop the item.

Verify each DONE against the artifact: `git ls-remote` for a push, the PR's
head SHA, the test output file the child named.

## Gate and merge

The parent decides when a lane may push or mark ready. Send the token with the
exact head it applies to: `"From <parent>: GATES GO <item> head <sha>"`. A lane
that pushed without one is told `"Stop now: no more git or cargo"` and its push
is reviewed before anything else.

A pi lane never pushes and gets no `GATES GO`: it commits in its own clone and
writes its report. The parent runs `hc-route collect`, `gate`, the end-of-batch
review and `land`, then pushes itself (SKILL.md § Pick the harness per lane).

## Clean up

After a lane's work is verified on the remote: `hc kill <item>`, `hc rm <item>`,
remove its worktree and build directory. `hc ls --all --label group=<batch>`
shows finished terminals still holding a record.

When the last lane reports, run the batch close-out in SKILL.md → Finish: sweep,
classify, ask the owner once, clean up, prove the label lists nothing.
