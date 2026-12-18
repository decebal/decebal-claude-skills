# Git discipline

Portable. No stack assumptions beyond git + a forge with squash or rebase merges.
The incidents behind these rules: `~/.claude/rules-reference/git-discipline-incidents.md`.
Hooks enforce several of them (`pr-guard`, `stack-guard`, the pre-push gate);
the text says what and why, the hook catches the miss.

## Confirm the branch is live before the first commit

Committing onto a merged branch strands the work: 61 commits once landed after
the PR merged, and none reached the trunk. At session start, after a resume, and
whenever a push behaves oddly:

```bash
gh pr list --head "$(git branch --show-current)" --state all --json number,state,title
```

`MERGED` means the branch is dead: branch fresh from `origin/main` (with
permission). `OPEN` is live. No PR and not the trunk: open a draft PR now.
`gates/sh/check-branch-not-merged.sh` is the pre-push backstop.

## One open PR per session

A session keeps at most one open PR per repo; everything it does while that PR
is open lands on it, including a fix for a red check inherited from the trunk.
A second PR needs the user's OK, which `pr-guard` asks for through the
permission prompt. Never offer a split as an option. One session once opened 29
PRs, four for one component in a day.

## One commit per author, merged by rebase

A PR reaches the trunk as at most one commit per author and the forge
rebase-merges, so every landed commit is one that was reviewed and tested. A
squash merge invents an untested commit and makes ancestry checks lie.

- Keep your own work at one commit. Collapse with
  `git reset --soft <base>` where `<base>` is the merge-base when the branch is
  yours alone, otherwise the other author's head. Never a commit count.
- Prove the collapse lost nothing: `git diff <old-head> HEAD` is empty.
- Push a collapse with `--force-with-lease=<ref>:<old-head>`, never bare `--force`,
  then re-run the gates: the new SHA has no status.
- Your commits go on top of another author's; never rewrite theirs. Their reflog
  is the only copy.
- Never rewrite the trunk or a merged branch.
- Set the forge to rebase-merge only; it does not count commits, so check by hand.
- Check the shape before marking ready, each author once and contiguous:
  `git log --reverse --format='%an' "$(git merge-base origin/<trunk> HEAD)"..HEAD | uniq -c`

## Squash and rebase merges break ancestry checks

Did a branch merge? `gh pr list --head <branch> --state all`, never
`git branch --merged`. Is my work on the trunk? Read it:
`git show origin/main:<path>`, and cross-check before concluding anything is
missing ([evidence-discipline.md](evidence-discipline.md)).

## Branches and pushes

- No pushes to the trunk unless the repo is commit-to-trunk.
- Create a branch only with explicit permission in the current message.
- No hook bypass (`--no-verify`, skip env vars): on a free-plan private repo the
  hooks are the only enforcement.
- Before a push, `git branch --show-current` and
  `git rev-parse --abbrev-ref @{upstream}` must not name the trunk. A worktree
  branch made from `origin/main` tracks it: push with `git push -u origin HEAD:<branch>`.
- Local branch name equals remote branch name.
- A push the owner must approve (release, tag, publish, a lease push a hook
  or classifier blocked): ask once with AskUserQuestion, then run it yourself
  and verify with `git ls-remote`. Never hand the owner a command to run. A
  `claude-guard` deny is retried after the yes with `INFRA_GUARD_OFF=1`, which
  turns it into a permission prompt; a child session reports the block to its
  orchestrator, who asks.
- No `git stash`, and no `checkout <ref> -- <path>`, `restore` or
  `reset --hard` on uncommitted work. Read other refs with `git show`.

## Several agents in one repo

- One worktree per agent ([agent-parallelism.md](agent-parallelism.md)); claim
  the task in the tracker before starting it.
- Stage by explicit path, never `git add -A`; check `git diff --cached --stat`.
- A push race (`cannot lock ref`): fetch, fast-forward, push again, confirm by
  reading the remote ref.
- Only the orchestrator collapses, once, after every sibling has pushed.

## Commits

- `<type>(<scope>): <description>`, lowercase, imperative, under 72 chars; type
  one of `feat` `fix` `refactor` `test` `docs` `chore`. The body explains why.
- No task-tracker ids in source or comments (`gates/rust/check-no-id-refs`).
- Every commit that merges builds.
- Commit only when asked, never others' work. Commit in the foreground and check
  `git log --oneline -1` before pushing: a commit chained to a push can fail its
  hook and ship the branch at its parent.

## Pull requests

- Title in conventional-commit form under 70 chars; body has summary bullets, a
  test-plan checklist and the design-doc link.
- Open a draft PR with the first pushed commit. It stays draft until the feature
  works end-to-end ([definition-of-done.md](definition-of-done.md)) and every
  author has one commit; a plan PR stays draft and the implementation lands on it.
- One feature, one PR. Size is never a reason to split.

## Stacked PRs

Base a PR on another open PR's branch only when it needs that code. Open each
layer as a draft with `--base <parent>`, one commit per author per layer, land
bottom-up, and restack the next layer onto the trunk
(`git rebase --onto origin/<trunk> <old-parent-head> <branch>`) before gating it.
Review each layer against its parent. `stack-guard` enforces the shape.
