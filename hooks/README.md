# Guard-rail hooks

Six hooks that make an agent safer and cheaper to run, shipped as **one
binary** — [`gates/rust/claude-guard`](../gates/rust/claude-guard).

| Subcommand | Event | Effect |
|---|---|---|
| `claude-guard pr-guard` | PreToolUse, Bash | Asks the user before `gh pr create` / `gh pr new` and branch creation while a PR this session created is open in that repo. The repo is the one the command runs in, following a leading `cd`. The prompt names the open PR and both paths: put the change on it, or open a second PR and merge the two later. Fails open |
| `claude-guard stack-guard` | PreToolUse, Bash | Stacked PRs open as drafts, land bottom-up, keep one commit per author per layer, and are never pushed carrying a parent's stale commits. Fails open |
| `claude-guard infra-guard` | PreToolUse, Bash | Denies or prompts on high-blast-radius commands, by blast radius rather than apparent simplicity |
| `claude-guard bash-hygiene` | PreToolUse, Bash | Blocks `\| tee` and combined redirects. Rewrites a repairable `2>&1` instead of blocking it. Chains and substitutions pass: `infra-guard` classifies every segment |
| `claude-guard prompt-number` | PreToolUse, Write/Edit | Denies creating `.prompts/NNN-*.md` when the number was never allocated |
| `claude-guard comment-hygiene` | Stop, opt-in (not in `configs/settings.json`) | Once per turn, feeds back the comment lines that turn's edits added, to be justified or deleted |
| `claude-guard target-guard` | PreToolUse, Bash | Denies a `CARGO_TARGET_DIR` or `--target-dir` inside an existing Cargo build directory, where `target-gc` can never expire it |
| `claude-guard release-guard` | PreToolUse, Bash | While a release gate run holds `~/.local/state/release-freeze.json`, denies new builds, test runs, `task`, and `git push` from the frozen checkout; running builds finish |
| `claude-guard ask-gate` | Stop | Blocks a turn that ends on a question typed into the reply, and sends it back to be asked through AskUserQuestion with options and a recommendation |
| `claude-guard disk-guard` | PreToolUse + PostToolUse, every tool | Warns under 5% free on any watched volume; under 2% denies every tool except AskUserQuestion, Read, Glob, Grep and cleanup-only Bash until the user answers; the reclaim session is exempt |
| `claude-guard disk-watch` | launchd, every 30 s | Under 3% free, starts the reclaim session; under 1%, pauses build and install processes with SIGSTOP (sparing the reclaim session's) and resumes them once space is back |
| `claude-guard disk-reclaim` | launchd job `disk-watch` kicks | One headless Claude Code session that frees space, with a deadline and a cleanup-only tool allowlist |
| `claude-guard pi-lane` | `pi-guard.ts`, every pi lane tool call | Reads `{tool,input,lane}`, checks it against `<lane>/policy.json` (wrapper-stripped command rules, a git subcommand allowlist, redirect and write targets resolved through symlinks, then `infra-guard` in-process) and prints one `allow`/`deny` line; logs one `guard.jsonl` line per call with no command text. Fails closed: unknown tool or missing policy denies, a bad request exits non-zero |
| `claude-guard trust '<cmd>'` | — | Vet a wrapper chain, record the judgement as a content hash |

## Why a binary and not shell

These were five shell scripts needing `jq` on every firing and `perl` on every
Bash call. Two things were wrong with that:

- **A missing dependency made a hook a silent no-op.** No `jq`, no guard — and
  nothing said so. That is the failure mode
  [`rules/testing-gates.md`](../rules/testing-gates.md) names: a gate that runs
  nowhere is indistinguishable from one that passes. A binary either exists or
  the hook command fails loudly.
- **Three process spawns before the first byte of policy**, on every Bash call
  you make: bash, then jq, then perl.

The port also made the decision matrix testable in-process. `infra-guard` returns
a `Decision` and `main` does the exiting, so all 34 cases run as ordinary tests
against a real lab repo instead of by spawning a script and parsing its output.

## Install

```sh
cargo install --path gates/rust/claude-guard
cp configs/prod-guard-tokens.txt ~/.claude/prod-guard-tokens.txt   # then edit it
```

Register them in `~/.claude/settings.json`. `configs/settings.json` carries the
same block; `skillsync hooks install` merges it in without touching other keys.

```json
{
  "hooks": {
    "PreToolUse": [
      { "matcher": "Bash",
        "hooks": [{ "type": "command", "command": "claude-guard infra-guard", "timeout": 10 }] },
      { "matcher": "Bash",
        "hooks": [{ "type": "command", "command": "claude-guard bash-hygiene", "timeout": 5 }] },
      { "matcher": "Bash",
        "hooks": [{ "type": "command", "command": "claude-guard pr-guard", "timeout": 10 }] },
      { "matcher": "Bash",
        "hooks": [{ "type": "command", "command": "claude-guard stack-guard", "timeout": 10 }] },
      { "matcher": "Bash",
        "hooks": [{ "type": "command", "command": "claude-guard target-guard", "timeout": 5 }] },
      { "matcher": "Bash",
        "hooks": [{ "type": "command", "command": "claude-guard release-guard", "timeout": 5 }] },
      { "matcher": "Write|Edit|MultiEdit",
        "hooks": [{ "type": "command", "command": "claude-guard prompt-number", "timeout": 5 }] },
      { "matcher": "*",
        "hooks": [{ "type": "command", "command": "claude-guard disk-guard", "timeout": 5 }] }
    ],
    "PostToolUse": [
      { "matcher": "*",
        "hooks": [{ "type": "command", "command": "claude-guard disk-guard", "timeout": 5 }] }
    ],
    "Stop": [
      { "hooks": [{ "type": "command", "command": "claude-guard ask-gate", "timeout": 5 }] }
    ]
  }
}
```

Use the absolute path (`$HOME/.cargo/bin/claude-guard …`) if `~/.cargo/bin` is not
on the hook's `PATH`.

### When the registered hooks and the installed build disagree

Every build is version 0.1.0, and two branches can each install over the other.
On 2026-12-12 a settings file registered `release-guard` while the installed
build, from another branch, lacked it. The usage line and exit 2 then blocked
every Bash call, including the `cargo install` that would have fixed it.

- A hook naming a guard the build lacks now **asks** on PreToolUse, saying which
  build is installed, and exits 0 on other events. The build cannot enforce a
  guard it does not have; a block also locks out the repair.
- `claude-guard doctor` lists registered `claude-guard` hooks this build lacks,
  the commit and branch it was built from, and whether `cargo install`'s record
  names the same source. `claude-guard --version` prints the stamp;
  `claude-guard guards` lists the hook subcommands.
- `skillsync hooks install` skips, and reports as `guard-unsupported`, a template
  guard the installed binary does not list. `skillsync check` reports registered
  guards it lacks. A binary too old to answer `guards` is not checked.

Install with `--force` after pulling: cargo skips a path install whose version
did not change.

Codex uses the same guards under `codex-guard` with `^Bash$` and `^apply_patch$`
matchers: [`configs/codex-hooks.json`](../configs/codex-hooks.json). Place it at
`~/.codex/hooks.json`, or let `skillsync hooks install` merge the guard entries
in; other hooks in that file are left alone. `codex-guard` is not a member of
`gates/rust` yet; install it from the branch that carries it.

## Decisions at a glance

What each guard does to a tool call. `allow` is silence. "Fails open" means any
error, unreadable payload or missing dependency allows the call.

| Guard | Deny (blocked) | Ask (user prompted) | Rewrite | Fails open |
|---|---|---|---|---|
| `infra-guard` | Live-service mutation, IAM, `terraform apply`/`destroy`, storage and artefact deletion, namespace or PVC delete, publish, force-push to a protected branch, `pkill`/`killall` (kill by PID instead), a wrapper chain that runs one of these | Other `kubectl`/`helm` writes, `kill -9`, `sudo`, `rm -rf` on root/home/`..`, any mutation touching a prod token, `--all`/`-A` mutations, a chain touching infra with no clean match | none | Deep wrapper layer only; literal layer always runs. `INFRA_GUARD_OFF=1` turns a deny into an ask |
| `bash-hygiene` | `\| tee`, `&>`, piped or file-redirected `2>&1`; `/tmp` paths when `CLAUDE_SCRATCH_DIR` is set | none | A trailing `2>&1` that is the sole redirect is removed | Unparseable payload allows |
| `pr-guard` | none | `gh pr create` / `gh pr new`, and branch creation, while a PR this session created is still open in that repo | none | No transcript, unreadable transcript, no GitHub remote, `gh` failing, 8 s deadline |
| `stack-guard` | Stacked `gh pr create` without `--draft`, without an open parent, or not containing the parent's head; `gh pr ready`/`gh pr merge` on a PR not based on the default branch, or on a stack root with more than one commit by an author; with a gate context set, `gh pr merge` without `--match-head-commit <head>` or with that status not `success`; `git push` carrying commits already on the default branch, a merged parent's old head, or missing a moved parent's head; a second own commit on a stacked layer | none | none | No GitHub remote, `gh` failing, an object not in the local store, 8 s deadline |
| `prompt-number` | `Write`/`Edit`/`MultiEdit` that would create `.prompts/NNN-*.md` with no `.prompts/.numbers/NNN` claim | none | none | File exists, no `.numbers/` store, archive moves, nested stage files, paths outside `.prompts/` |
| `comment-hygiene` | Stop, once per turn, when the turn's Edit/Write/MultiEdit calls added non-doc comment lines | never | none | Any event but Stop, `stop_hook_active`, unreadable transcript |
| `ask-gate` | Stop, once per turn: a prose line ending in `?`, or handing over a decision ("want me to", "your call", "decisions for you"); code and `>` quotes skipped | none | none | `stop_hook_active` (second stop passes), no message, unreadable transcript |
| `target-guard` | `CARGO_TARGET_DIR=<dir>`, `--target-dir <dir>` or `--target-dir=<dir>` where a proper ancestor of `<dir>` holds Cargo's `CACHEDIR.TAG` | none | none | No target dir named, a dir outside every build directory, unparseable payload |
| `release-guard` | `cargo` build, test, check, clippy, nextest, run, install, bench or doc; `bun` run, test, build, x, install or add;, `bunx`, `npm`, `npx`, `pnpm`, `yarn`, `task`, `vitest`, `playwright`, `tauri`, `git push` whose repo (cwd, `cd`, `-C`, `--git-dir`, `--work-tree`) is the freeze file's `checkout`, or any push when it names none (through `env`, `rtk`, `timeout` and env assignments) while the freeze file names an expiry in the future | none | none | No freeze file, unreadable or expired file, a push from another checkout, any other command |
| `disk-guard` | Any tool but AskUserQuestion, Read, Glob, Grep and a Bash call made only of `freeing_cmds`, outside the reclaim session, while a watched volume is under `floor_pct` free and no "Continue anyway" override covers it | none | none | No `HOME`, unreadable volume, read-only volume, malformed config (defaults apply) |

Every guard fails open; none fails closed. The table is a summary of the sources
in `gates/rust/claude-guard/src`. Check the binary when in doubt:
`claude-guard <sub> < payload.json`.

Check the installed binary, not the source: feed a subcommand a payload on stdin
and read its decision. For `pr-guard`, a transcript that records an open PR of
yours plus a branch-creation command must print an `ask`:

```sh
claude-guard pr-guard < payload.json   # {"tool_name":"Bash","tool_input":{"command":"git switch -c x"},"transcript_path":"…","cwd":"…"}
```

**Who edits `settings.json`.** In auto mode an agent can build, `cargo install`
and register a hook, but the classifier refuses an agent's edit that grants the
agent a permission (`permissions.allow`) as Self-Modification, and it refused
some earlier settings edits the same way. Add permission rules yourself.

## pr-guard

One agent session keeps at most **one open PR per repo**. While a PR the
session created is still open, `gh pr create` / `gh pr new` and branch creation
in that repo go to the permission prompt. The user decides: allow, and the
command runs; decline, and the change goes on the open PR's branch. The rule it
enforces is
[`git-discipline.md` § One open PR per session](../rules/git-discipline.md#one-open-pr-per-session).

**Why a hook.** One session created 29 PRs in a single repo; one UI component
took four in a day, the last a 4-line fix for the red check on the PR still open
beside it. The rule against it was loaded, and had been broken twice before.
Prose did not hold, so the tool call is checked instead.

| Asks while a session PR is open | Allowed |
|---|---|
| `gh pr create`, `gh pr new` (with `-R`/`--repo` in `OWNER/REPO`, `github.com/…` or URL form, `GH_REPO=`, `rtk`/`env`/`command` wrappers, in any segment of a chained command) | `gh pr create --help`, `gh pr list`, `gh pr view`; text inside a heredoc body |
| `git switch -c`/`--create`, `git checkout -b`, `git worktree add -b`, `git branch <name>` (with `git -C <dir>`); `switch -C`, `checkout -B`, `worktree add -B` and `branch -f` only for a branch that does not exist yet | `git branch` listing, `-d`, `-m`, `--show-current`, `-u`, combined flags such as `-dr`; moving an existing branch (`git branch -f main origin/main`); `git switch main`; `git worktree add --detach` |
| | A quoted mention (`git commit -m "gh pr create later"`) |
| | Any command once the PR merged or closed |

**How it finds the session's PRs.** It reads the transcript at the payload's
`transcript_path`. A PR the session created is recorded on the tool result as
`toolUseResult.gitOperation.pr` with `action: "created"`; a result without that
record is matched by joining the PR-creation `tool_use` to its `tool_result`
and reading `github.com/<owner>/<repo>/pull/<n>` from the text. `toolUseResult`
is sometimes a plain string, so the reader type-checks before indexing. Then
one `gh pr list --state open --author @me` shows which are still open.

**The way out.** A second PR is the user's call, made at the permission prompt.
The agent runs the command; the prompt names the open PR and its branch, and
the user allows it or declines and keeps the change on that branch.

**Check the installed binary after pulling.** `claude-guard` keeps version
`0.1.0`, so `cargo install` reports nothing to upgrade and a machine can keep an
old build. Reinstall with `cargo install --force --path gates/rust/claude-guard`,
then probe it as above.

**Fails open** on: no transcript path, an unreadable or garbled transcript, no
GitHub `origin` remote, `gh` missing or failing, and the 8 s deadline shared by
every child. `git` and `gh` run as children the hook owns; on the deadline they
are killed, then reaped. Measured on a real transcript with live `gh`: allow
1.13 s, deny 0.85 s, from the build that denied; the ask build is not re-measured. Every other command returns before the transcript is
opened.

**Known limits.** It sees only its own session: several sessions can each hold
an open PR. A PR opened by hand, before the session, or through `gh api … -X
POST` does not count.

## stack-guard

A PR is **stacked** when its base is another PR's head branch rather than the
repo's default branch. The guard reads the live PR graph with `gh` and the local
branch with `git` before the command runs, and holds stacks to the rule in
[`git-discipline.md` § Stacked PRs](../rules/git-discipline.md#stacked-prs).

**Why a hook.** The rule was "never stack", and on 2026-11-10 one contributor
had five hand-built chains open in one repo: none gated, several layers with
more than one commit by one author, one carrying a stale copy of its parent's
commit. Stacks are allowed now, so the guard checks the mechanics a hand-built
stack gets wrong.

| Command | Denied when |
|---|---|
| `gh pr create --base <b>` | `b` is not the default branch and: it has no open PR; `--draft` is missing; or the head does not contain that PR's head commit |
| `gh pr ready [<pr>]` | the PR's base is not the default branch; or it roots a stack (an open PR is based on it) and an author has more than one commit on it |
| `gh pr merge [<pr>]` | the PR's base is not the default branch; or it roots a stack and an author has more than one commit on it. With `git config stack-guard.gate-context <status>` set: `--match-head-commit <head>` is missing, or `<status>` on that head is not `success` |
| `git push` | the pushed commits include patches already on `origin/<default>` under other SHAs (a parent landed); or the branch's open PR is stacked and still contains its **merged** parent's old head, or no longer contains its **open** parent's head |
| `git commit` (not `--amend`/`--fixup`) | the branch's open PR is stacked and you already have a commit on it since the parent's head |

Each deny names the restack command: `git rebase origin/<default>` for commits
already upstream, `git rebase --onto origin/<default> <old-parent-head> <branch>`
after a parent merged.

**The gate context.** `stack-guard` never runs a gate. A repo that posts a
commit status from its own gate (Longhand's `task gates` posts
`longhand/gates`) names it once, and merges then require it:

```sh
git config stack-guard.gate-context longhand/gates
```

**Cost.** A push or commit on a branch with no stacked PR costs one `gh pr list`;
measured against a live repo, a push check took 0.74 s.

**Limits.** It sees commands run through the agent. A merge from the GitHub UI or
a plain terminal is not checked; the `git push` check also covers contributors who
run neither agent only if their repo's own pre-push hook does the same.

## infra-guard

Denies live-service mutation, IAM changes, `terraform apply`/`destroy`/state
surgery (bare and `-chdir=`), storage and artefact deletion, `helm uninstall`,
`kubectl delete` of a namespace or PVC, direct package publishes, force-pushes
to a protected branch, and `pkill`/`killall`, whose deny names the rewrite: list
with `pgrep`, then `kill <pid>`. Prompts for other `kubectl`/`helm` writes,
`kill -9`, `sudo`, `rm -rf` on a root, home or `..` path, and any mutation touching
a production identifier.

Production and non-production identifiers live in `prod-guard-tokens.txt`,
resolved from `CLAUDE_PROJECT_DIR`, then the session cwd, then `~/.claude/`. A
mutating command matching both a prod and a non-prod token is denied outright, so
one command can never span environments.

### Wrapper chains

A blocked command hidden one layer down is still a blocked command, so the guard
follows chains inside the repo and classifies what they actually run:

- `[cd <dir> &&] bash|sh|source|. <path>`
- `./<path>.sh`, `<dir>/<path>.sh` — direct execution, no interpreter
- `make [-C <dir>] <target>`, `$(MAKE) <target>`
- `[cd <dir> &&] bun|npm|pnpm run <script>`, and the `--cwd`/`--prefix`/`-C` forms

`-C` and `--cwd` matter more than they look. Any convention that prefers them over
`cd <dir> && …` routes every command through the flag form, so a resolver blind to
it is blind to the common case.

A path is followed only in command position, so `grep push x.sh`, `cat x.sh` and
a path inside a quoted argument (`claude "read x.sh"`) reach nothing. Runner
prefixes (`timeout 300`, `env`, `xargs`), `bash -c`/`eval` bodies, `| bash`,
`bash < x.sh` and `find -exec` are followed.

Inside a followed script each executed command is classified on its own. `echo`
and `printf` text, comments, and heredoc bodies not fed to a shell are not
commands; a substitution inside them (`echo "$(git push -f origin main)"`) is.
A force-push rule needs `git push`, a force flag and a protected branch in one
command, not on three lines of the same file.

`INFRA_GUARD_DEPTH` sets how many layers to follow: default 5, 0 follows none
while leaving the literal tiers untouched. A non-numeric value falls back to the
default rather than to 0, so a typo cannot silently drop the layer. Layers count
per hop and a make recipe is a hop — at depth 1 `make deploy` sees the recipe text
(catching an inlined `gcloud run deploy`) but not the body of a script the recipe
calls, which is depth 2.

Only a *mutating* use of an infra tool or a production identifier is a risk
signal. Read-only invocations (`gcloud … list`, `terraform plan`,
`gcloud logging read`) and comment lines are ignored, so ordinary wrappers stay
silent — without that rule the deep layer prompts on everything and gets switched
off, which defeats it.

If a chain prompts and is genuinely safe, fix the guard or record your review:

```sh
claude-guard trust '<command>'
```

That hashes every resolved unit — script contents, make recipe text, package
script text — and trusts the chain until any of them changes. Editing a Makefile
recipe busts the cache even when no script file changed. Lowering the depth to
silence a prompt removes the protection instead of fixing it.

`INFRA_GUARD_OFF=1` downgrades a deny to a prompt. It never silently allows.

### Known limits

- A script referencing a sibling by a path relative to a `cd`'d subdir is not
  resolved. The `cd <dir> && bash <path>` form itself is.
- A dynamic command naming no infra tool is a silent blind spot. That includes
  a force-push whose branch is a variable (`git push --force origin "$b"`).- Resolution stops at installed binaries, anything outside the repo, and
  `node_modules`/`dist`/`build`.

The first two are backstopped by the literal layer plus the trust hashes.

## prompt-number

Denies a `Write` or `Edit` that would CREATE `.prompts/NNN-<slug>.md` when
`.prompts/.numbers/NNN` does not exist. That claim file is how
[`prompt-id`](../gates/rust/prompt-id) reserves a number, and reserving it is the
only thing that stops two worktrees being handed the same one — `.prompts/` is
gitignored, so each worktree holds its own near-empty copy and a session that
numbers by looking around lands on a number the main checkout already used.

**This exists because prose could not reach the call that caused the damage.**
The file that made it a rule was created by a bare `Write`, in a session that
never invoked the slash command carrying the instruction; it reasoned about the
naming convention and never about allocation. There was no wording anywhere that
would have been read. A tool-call guard is read by construction.

It fails open in every direction that is not that exact call:

| Situation | Why it allows |
|---|---|
| The file already exists | Editing an old prompt is ordinary work. The damage is issuing a number, not revising a file |
| The store has no `.numbers/` | The repo never adopted the allocator; denying there is hostile and prevents nothing |
| `.prompts/completed/NNN-…` | An archive move, not an allocation |
| `.prompts/NNN-topic/NNN-topic.md` | A stage inside a directory whose number was claimed when the directory was made |
| Anything outside a `.prompts/` directory | Not this guard's ground |

The remediation names `prompt-id alloc <slug>`, which claims the number and
creates the file, so there is no window between being handed a number and using
it.

## Token cost

What a hook emits on certain channels is billed to the model's context, so payload
size is a running cost rather than a one-off. Three routing rules decide what is
actually billed:

- `permissionDecisionReason` reaches the model **only on `deny`**. On `ask` and
  `allow` it is shown to the user alone — the ask tier is free.
- `additionalContext` is inserted into the conversation and saved in the
  transcript, so it is re-sent on every later request in the session. A payload
  here is paid for the rest of the session, not once.
- exit-2 stderr reaches the model as the denial reason. Exit-0 stdout does not.

Two rules follow, both applied here:

1. **Never restate in a hook payload what `CLAUDE.md` already carries.** Point at
   it instead. Doing that to `comment-hygiene` took it from ~172 to ~57 tokens per
   firing, on a hook that fires on roughly half of all edits.
2. **Prefer `updatedInput` to a block** wherever the command can be repaired
   without changing what it runs — a block costs a round trip as well as its
   message. `bash-hygiene` rewrites a trailing `2>&1` that is the sole redirect,
   because the harness captures both streams anyway. Piped and file-redirected
   forms still block: there the merge decides what the next stage reads.

Payload size used to be a script that PRINTED the numbers. It is now a set of
ceilings that FAIL — a report tells you the payload grew after you shipped it,
and only if someone runs it. See `payload_size_tests.rs`.

Current: `comment-hygiene` ~57 tok, `bash-hygiene` block ~31 tok, `infra-guard`
deny ~25 tok, `prompt-number` deny ~45 tok.

## disk-guard and disk-watch

Agents fill disks: worktrees, `target/` and `node_modules` per worktree, and
sparse disk images that never give space back to their host. On 2026-12-10 an
external drive reached 96% used (41 GiB free of 931 GiB) with a 671 GiB image
holding 120 GiB of data.

Two layers, because a hook only fires when an agent calls a tool:

| Free space on any watched volume | What happens |
|---|---|
| under `warn_pct` (5) | PostToolUse adds one line of context, at most once per ten minutes |
| under `reclaim_pct` (3) | `disk-watch` kicks the `com.claude-guard.disk-reclaim` job: one headless Claude Code session whose only job is freeing space (below) |
| under `floor_pct` (2) | PreToolUse denies every tool except AskUserQuestion, Read, Glob, Grep and a Bash call whose every command is in `freeing_cmds` (`target-gc`, `rm`, `git worktree remove`, `cargo clean`, `brew cleanup`, `du`, `df`, ...), matched on the literal first word and the subcommand in position. `$`, backticks, parentheses, braces, backslashes, a second line and redirection other than to `/dev/null` reject the whole line. The reason tells the agent to ask: header "Disk floor", options "Free space first", "Continue anyway", "Stop this session". The reclaim session is exempt |
| "Continue anyway" answered | PostToolUse on AskUserQuestion records an override half a point below the current level; the guard asks again past it |
| under `pause_pct` (1) | `disk-watch` sends SIGSTOP to `pause_procs`, except the reclaim session's process tree and any process whose own command line frees space (`cargo clean`), notifies, and SIGCONTs them once every volume is a point above `pause_pct` |

Watched volumes: the boot disk (through `/System/Volumes/Data`, since `/` is
the sealed read-only system volume) and every writable mount under `/Volumes`.
A disk image mounted elsewhere reports its host's free space, so it is covered.

Optional `~/.claude/disk-guard.toml`. Numbers are quoted, because the shared
config reader takes strings only:

```toml
warn_pct = "5"
reclaim_pct = "3"
floor_pct = "2"
pause_pct = "1"
pause_procs = ["cargo", "rustc", "clippy-driver", "sccache", "pnpm", "npm", "bun", "esbuild"]
# volumes = ["/System/Volumes/Data", "/Volumes/Extreme Pro"]   # replaces discovery
```

State lives next to it: `disk-guard-override`, `disk-guard-warned`,
`disk-guard-paused` (the PIDs `disk-watch` stopped), `disk-guard-watch.log`,
and for the reclaim session `disk-guard-reclaim.pid`, `disk-guard-reclaim-last`,
`disk-guard-reclaim.log` and `disk-guard-reclaim-report.md`.

### The reclaim session

`claude-guard disk-reclaim` runs `claude -p` with a fixed prompt: free space on
the fullest volume until it is back above `warn_pct`, deleting only what
regenerates (target-gc evictions, clean worktrees untouched for 24 hours whose
work is pushed or merged, package and container caches, detached sparse
images), and write anything doubtful, DerivedData and `~/Library/Caches`
included, to `disk-guard-reclaim-report.md` for a person.

- **One at a time.** launchd runs one instance of a job, the pid file stops a
  manual run racing it, and `disk-watch` waits `reclaim_every_mins` (60) after
  a start before kicking again.
- **Owned.** launchd reaps `disk-reclaim`; `disk-reclaim` holds the `claude`
  process group, kills it at `reclaim_timeout_mins` (20) or on SIGTERM, and
  waits for it.
- **Unattended but fenced.** `--permission-mode dontAsk` with an allowlist
  (`reclaim_tools` replaces it): anything not on it is denied without a prompt.
  The other hooks still run. A command-rewriting hook such as `rtk` changes
  `df -h` to `rtk df -h` before the permission check, so each Bash rule has an
  `rtk` twin. There is no `rm` rule: a `*` in it would also match a second path.
- **Past the floor.** It carries `CLAUDE_GUARD_RECLAIM=1`; hooks inherit Claude
  Code's environment, so `disk-guard` lets it through. A Bash call cannot set
  that for the hooks.
- `claude-guard disk-reclaim --dry-run` gives it read-only tools and asks for
  the report only. `reclaim_claude` names the `claude` binary when launchd's
  PATH (captured at install) does not find it.

`DISK_GUARD_CONFIG=<path>` points one session at another config, with its
state beside that file. Raising the floor in the shared config blocks every
session on the machine at once; to see the guard fire, start one session with
`DISK_GUARD_CONFIG` naming a config whose `floor_pct` is above current free
space.

Load the watcher with `claude-guard disk-watch install`. It writes
`~/Library/LaunchAgents/com.claude-guard.disk-watch.plist` and
`com.claude-guard.disk-reclaim.plist` and bootstraps both.
launchd owns each tick, so nothing outlives it. `node` is not in the default
pause list: Claude Code itself may run under it.

## Session hooks from other gates

Two more binaries report at `SessionStart`. Both say nothing when there is
nothing to say, because `SessionStart` stdout is added to the model's context.

| Command | Says something when |
|---|---|
| `orphan-sweep --quiet --min-age 600` | A known-leaky process was reparented to init and is still running |
| `target-gc hook` | Free space is under the floor, the last scheduled cleanup failed, or none has run in three hours |

```json
{ "hooks": { "SessionStart": [
  { "hooks": [{ "type": "command", "command": "$HOME/.cargo/bin/target-gc hook", "timeout": 10 }] }
] } }
```

`target-gc` is its own crate ([decebal/target-gc](https://github.com/decebal/target-gc));
its plugin (`/plugin install target-gc@target-gc`) registers this hook for you.
`target-gc hook` only reads the record the hourly job leaves, plus one `df`.
The eviction itself runs under launchd or a systemd user timer
(`target-gc install`), which owns and reaps it; a hook that started it would
leave a child outliving its session. See
[docs/target-dir-cleanup.md](../docs/target-dir-cleanup.md).

## Tests

```sh
cargo test --manifest-path gates/rust/Cargo.toml -p claude-guard
```

63 tests, no external dependency and nothing to skip. The matrix covers both
layers, the depth dial, the quoted-string skeleton, the read-only exclusions, the
rewrite guards, and the trust cache busting when a recipe changes. Changing a
pattern means re-running them.
