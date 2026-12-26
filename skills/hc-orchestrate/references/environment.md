# Building the environment

What exists on disk before the first `hc run`. A child that finds a missing
install, a shared worktree or an unreadable brief halfway through has wasted
its run, so every step here is checked before moving on.

## 1. Address and state directory

```sh
printenv HC_TERMINAL_ID                      # your address; empty = not in hc
mkdir -p ~/.local/state/hc-orchestrate/<batch>
```

The state directory holds the briefs, the roster and any long reports. It
survives a crash, which is what lets `references/recover.md` re-brief a session.

## 2. Worktrees: one per writing session

Find the repo's own worktree tool first. It usually knows what a fresh tree is
missing (dependency installs, generated artifacts, a warm build directory, MCP
config). Look, in order:

1. `tooling/scripts/agent-worktree.sh` (Longhand):
   ```sh
   tooling/scripts/agent-worktree.sh create <name>            # own branch off origin/main
   tooling/scripts/agent-worktree.sh create <name> --on <br>  # detached, on an existing branch
   tooling/scripts/agent-worktree.sh seed <name>              # repair a partial seed
   ```
   It exits non-zero when seeding is incomplete; do not launch into that tree.
   Creating a branch still needs the owner's permission; `--on` does not create one.
2. The repo's `CLAUDE.md` / `AGENTS.md` / `docs/` naming a worktree script.
3. Plain git, then seed by hand:
   ```sh
   git worktree add --detach <root>/<name> origin/<base>
   # install dependencies in <root>/<name> (bun install, npm ci, uv sync, ...)
   # warm Rust build dir on APFS: cp -Rc <primary>/target <root>/<name>/target
   ```

Put worktrees in a sibling `<repo>-agents/` directory (or the repo's configured
root), never in `/tmp`. Read-only roles (reviewer, scout, investigator) get no
worktree: they run in the primary checkout or in the worktree they review.

## 3. Briefs

**Batch brief**, `~/.local/state/hc-orchestrate/<batch>/brief.md`:

```markdown
# <batch>

Parent: <your HC_TERMINAL_ID> (<your name>). Report with `hc send <parent> "..."`.
Contract: read ~/.claude/skills/hc-orchestrate/references/child.md and follow it.

## Outcome
<what is true when the whole batch is done, as a job a person can finish>

## Roster
| name | role | worktree | owns | must not touch |
|---|---|---|---|---|
| <a>-build | builder | <path> | src/x/** | tests/**, other worktrees |
| <a>-test  | tester  | <path> | tests/x/** | src/** |
| <a>-review| reviewer| <path> (read-only) | nothing | everything |

## Gates and lock
<exact commands>, each run as `cos lock run -- <cmd>`.

## Stop conditions
- No push, merge, ready-for-review or tracker write without `GATES GO <head>`.
- No new terminals, workflows or agents.
- Siblings do not message each other; everything goes through the parent.
```

**Per-session file**, `~/.local/state/hc-orchestrate/<batch>/<name>.md`: the
role, the item (bead id, PR number, file set, hypothesis), the worktree, and
the done-when for this session alone. A reviewer's file says what it reviews
(the finished work at the heads named in the REVIEW message, against the
batch's done-when) and where it writes findings.

## 4. Launch and verify

```sh
hc run --bg --outlive-parent --name <name> --label group=<batch> --label role=<role> \
  --cwd <worktree> claude --permission-mode <mode> "<launch line>"
hc get <name>              # first_message.sent must be true
hc read <name> --lines 0   # a trust dialog may need: hc keys <name> down enter
```

Launch the rest only after the first one is working. Then write the roster to
`~/.local/state/hc-orchestrate/<batch>/roster.md` (name, terminal id, role,
harness, worktree, and the `hc-route` decision id for a pi lane) and show the
owner the same table.

## 5. Queue

Items beyond the live cap go in `roster.md` under `## Queued`. When a lane's
DONE is verified, kill and remove it, create the next worktree, and launch the
next item into the freed slot before the next `hc wait`.
