# Git discipline

Portable. No stack assumptions beyond git + a forge with squash or rebase merges.
The incidents behind these rules: `~/.claude/rules-reference/git-discipline-incidents.md`.

## Before you commit: confirm the branch is LIVE (first thing, every session)

**The most expensive git failure: committing onto a merged (dead) branch.** 61
commits once landed on a branch after its PR had merged, and none reached the
trunk.

- **At the start of every session, and after any resume, before the first
  commit:**
  ```bash
  B=$(git branch --show-current)
  gh pr list --head "$B" --state all --json number,state,title
  ```
  - **`MERGED`** → the branch is DEAD. Do not commit. `git fetch origin main`,
    then (with permission) `git switch -c <type>/<name> origin/main`.
  - **`OPEN`** → live, carry on.
  - **No PR** and not the trunk → work waiting to strand. Open a PR now.
- **Re-check on long sessions** and whenever a push behaves oddly: a branch can
  merge out from under you.
- **Never inherit a branch blindly.** A session that starts on a branch it did
  not create runs the check first.
- **Automate it:** `gates/sh/check-branch-not-merged.sh` is the pre-push gate. It
  runs before any bypass path and fails open only when `gh` is unavailable.

## One open PR per session

**A session keeps at most one open PR per repo. Everything the session does
while it is open lands on it**: a fix the PR needs to go green (a red check it
inherits from the trunk included), a follow-up on the same surface, discovered
work, and the next thing the user asks for. A second open PR needs the user's
OK: `pr-guard` asks through the permission prompt, the user answers it, and the
agent runs the command. Never hand the user a command to paste. Never offer a
split ("two PRs?") as an option. Once the PR merges, the next request starts
the next PR.

**The cost, 2026-09-29:** one session created 29 PRs; one component took four
in a day, the last a 4-line fix for the red check on the PR still open beside
it. The rule was written down and loaded, and did not hold.

- **Enforced by `claude-guard pr-guard`** (PreToolUse, Bash): asks the user,
  through the permission prompt, before `gh pr create` / `gh pr new` and branch creation (`switch -c`, `checkout -b`,
  `worktree add -b`, `branch <name>`) while a PR this session created is still
  open in that repo. It reads the session's PRs from its transcript, checks them
  with one `gh pr list`, and allows on any error or at an 8 s deadline.

## One PR = one commit per author, merged by rebase

**A PR reaches the trunk as at most ONE commit per author, and the forge
rebase-merges.** Each commit that lands is then a commit that was reviewed and
tested; a squash merge invents a new commit nobody ran anything against, which
is what makes ancestry checks lie. One commit per author, not one per PR, so
fixing someone else's PR never means rewriting their commit: yours goes on top.

- **Keep your own work at one commit.** Amend as you go, or collapse before
  review. Reset to the last commit that is not yours: the **merge-base** when
  the branch is yours alone, otherwise the other author's head. Never a commit
  count: `HEAD~11` swallows whatever the trunk or a co-author put there.
  ```bash
  git reset --soft <merge-base-or-other-author-head>
  git commit -F <message-file>
  ```
- **Your commits sit on top of theirs.** Fetch, fast-forward onto their head,
  commit, push. Never reorder, rebase or squash across an author boundary.
- **Prove the collapse lost nothing:** `git diff <old-head> HEAD` must be empty.
- **Push a collapse with a pinned lease**, `--force-with-lease=<ref>:<old-head>`,
  never bare `--force`. Adding a commit on top needs no force at all.
- **Set the forge to rebase-merge only.** It forbids squash and merge commits;
  it does not count commits, so the per-author count is checked by hand.
- **Re-run the gates afterwards.** A new or collapsed commit is a new SHA with
  no status.

### The carve-out, stated exactly

| Rewriting | Allowed? |
|---|---|
| Your own commits on an unmerged branch | **Yes**: amend and collapse them, `--force-with-lease` pinned to the old head |
| Another person's or session's commits | **No.** Add yours on top; ask them to collapse theirs. Their reflog is the only copy |
| The trunk | **No** |
| A branch whose PR already merged | **No**: it is dead; branch fresh |

Check the shape before marking ready: each author appears once, in one
contiguous run.
```bash
git log --reverse --format='%an' "$(git merge-base origin/<trunk> HEAD)"..HEAD | uniq -c
```

## Squash and rebase merges break ancestry checks

Both land the work under a new SHA, so anything that reasons about ancestry lies.

- **Did a branch merge?** `gh pr list --head <branch> --state all` → `MERGED`.
  Never `git log main..branch` or `git branch --merged`.
- **A merged branch is dead.** Don't continue on it, rebase it, or cherry-pick
  from it.
- **Is my work on the trunk?** Read the code: `git show origin/main:<path>`.
  Cross-check with a second signal before concluding anything is missing
  ([evidence-discipline.md](evidence-discipline.md)); a wrong "it's missing"
  triggers a needless re-land.

## Branch discipline

- **NEVER push to the trunk**, unless the repo's own instructions make it a
  commit-to-trunk repo.
- **A push the owner must approve (a release, a tag, a publish): ask once with
  the question tool, then run it yourself.** Never stop with push commands for
  the owner to paste, and verify the result with `git ls-remote`. 2026-12-09:
  a release ended on "the user must push manually", and the owner answered
  "you should not need to wait on me to push, do it".
- **NEVER create a branch without explicit permission** in the current message.
- **NEVER bypass the hooks**: no `--no-verify`, no skip env var.
- **Before EVERY push, read both:**
  ```bash
  git branch --show-current                # must not be the trunk
  git rev-parse --abbrev-ref @{upstream}   # must not be origin/<trunk>
  ```
  A worktree branch made from `origin/main` tracks it by default: push with
  `git push -u origin HEAD:<type>/<name>`.
- **Local name = remote name.** Never `git push origin local:different-remote`.
- **Never rewrite history that is not yours** (see the carve-out).
- **Never `git stash`.** Use a branch.
- **Never run destructive git on uncommitted work**: no `git checkout <ref> -- <path>`,
  `git restore`, or `git reset --hard`. Read other refs with `git show` / `git diff`.

## Multi-agent coordination

- **Isolate the tree, not the branch.** One `git worktree` per agent removes
  file-stomping and build-lock contention ([agent-parallelism.md](agent-parallelism.md)).
  Own branch: `git worktree add -b <type>/<name> <path> origin/main`. Shared
  branch: `git worktree add --detach <path> origin/<branch>`, commit, then
  `git push origin HEAD:<branch>`.
- **Stage by explicit path**, never `git add -A` / `git add .`, and check
  `git diff --cached --stat` before committing: the tree may hold another
  agent's files.
- **Expect push races** (`cannot lock ref`): fetch, fast-forward onto the new
  tip, push again, and confirm by re-reading the remote ref, never by the exit
  code.
- **Claim a task before starting it** in the tracker.
- **Only the orchestrator collapses, once, at the end.** While siblings still
  push to a shared branch, nobody amends or force-pushes it.

## Commits

- `<type>(<scope>): <description>`, lowercase, imperative, under 72 chars; type
  one of `feat` `fix` `refactor` `test` `docs` `chore`. The body explains why.
- **Never a task-tracker id (`t-…`, `bd-…`, `PROJ-123`) in source**, comments
  included. Commit messages and `docs/` are exempt. `gates/rust/check-no-id-refs`
  enforces it.
- **One PR, one commit per author.** Discovered work, blocking fixes included,
  goes on the open PR. Your collapsed commit's message lists what you added.
- **The build must pass at every commit that merges.** Rebase-merge lands each
  author's commit on the trunk, so each one is a state someone can check out.
- **Don't commit others' work, and don't commit unless asked.**
- **Commit in the foreground, check `git log --oneline -1` shows YOUR commit,
  then push.** A commit chained to a push can fail its hook and ship the branch
  at its parent: an empty branch that cannot open a PR.

## Pull requests

- **Title** in conventional commit format, under 70 chars. **Body:** summary
  bullets, test-plan checklist, link to the design doc.
- **Open the PR with the first pushed commit, as a DRAFT.** A branch with
  commits and no PR is invisible; at ~5 commits with no PR, stop and open one.
- **Draft until the feature is fully implemented; ready only then.** Ready
  means the feature works end-to-end ([definition-of-done.md](definition-of-done.md)),
  not that a slice, a plan or a doc is finished. A plan PR stays draft and the
  implementation lands on it. Ready is a claim the whole thing can merge.
  2026-11-07: a plan-only PR (#1846) was marked ready; the owner made it draft
  and set this as a key practice.
- **Not ready while any author has more than one commit.** Each author
  collapses their own; re-run the gates on the new head, then mark it ready.
- **One feature = one PR**, unless it depends on another open PR's code; then it
  is a stack layer (below). Branching from a convenient local branch is not a
  dependency: that PR targets the trunk.
- **Size is never a reason to split or pause** ([definition-of-done.md](definition-of-done.md)).
- **A branch reused after its PR merged needs a NEW branch**, not a new PR on it.

## Stacked PRs

A PR may be based on another open PR's branch when it needs that PR's code.

- **Open a layer as a draft** with `--base <parent branch>`. It is marked ready
  only once its base is the trunk.
- **One commit per author per layer.** A second author's work is its own layer
  on top, not a commit on the first author's branch.
- **Land bottom-up.** Merge the bottom layer, restack the next onto the trunk
  (`git rebase --onto origin/<trunk> <old-parent-head> <branch>`), gate it, then
  merge it. Rebase and squash merges put the parent on the trunk under new SHAs,
  so an unrestacked layer replays the parent's commits.
- **Review each layer's own diff**, against its parent, and gate each layer's
  head. A gate verdict on an upper layer goes stale whenever the parent moves.
- **Enforced by `stack-guard`** in `claude-guard` and `codex-guard` (PreToolUse,
  Bash). With `git config stack-guard.gate-context <status>` set, a merge also
  needs that status at `success` on the exact head, merged with
  `--match-head-commit`.

The cost behind it, 2026-11-10: with stacking banned, one contributor had five
hand-built chains open in one repo, none gated, several layers carrying more than
one commit by one author, and one carrying a stale copy of its parent's commit.
