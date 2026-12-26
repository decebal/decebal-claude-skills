# 0001. Route hc-orchestrate builder lanes to pi by code, sandbox and guard them, shadow first

Date: 2026-12-26. Status: proposed; rollout step 1 approved by the owner on 2026-12-26 as a
shaping bet, the rest awaits re-review.

## Decision

`hc-orchestrate` already says which harness each lane runs on (`SKILL.md` § Pick the harness per
lane): orchestrator, conductor, reviewer, scout and investigator on `claude`; builder and tester
lanes on well-understood work on `pi` through the ChatGPT or Grok plans, OpenRouter on overflow,
and a local Ollama model for private data. That table is the baseline. This decision adds three
things to it.

1. **Every pi lane runs in its own clone, behind a guard, with every shell command in an OS
   sandbox.** The lane gets a private clone of the branch, not a linked worktree, so nothing it
   does to git reaches the orchestrator's repository; the orchestrator fetches its commits. pi
   itself runs with a scrubbed environment, its own copy of one provider's credentials, no
   extensions but `pi-guard`, no MCP and no skills. `pi-guard` sends every tool call to
   `claude-guard pi-lane`, which refuses shared-state commands and out-of-lane file access, and it
   runs every allowed shell command under Anthropic's sandbox runtime (`srt`): no network, writes
   only inside the lane directory and the build lock, reads only from an allowlist. That stops a
   lane, and any code it runs, from pushing, opening a PR, publishing, reaching the tracker or
   reading the owner's credentials. The orchestrator pushes after its gates and the Claude review.
2. **`hc-route` applies the table in code.** A Rust binary decides from the lane's role, its
   declared confidence tier, its declared writes, a scan of its own text and live provider signals
   whether a lane may leave Claude and which provider it gets. Jev (TypeSafe System One) answers
   three questions that can only keep a lane on Claude, keep it local, or set model and thinking;
   no answer makes a lane eligible for pi. A private lane never reaches Jev.
3. **Decisions are logged and promoted.** `hc-route launch` builds and starts every pi lane, and
   logs the advice, the launch and the outcome. In shadow mode it launches the harness the
   orchestrator chose by hand from the table and records whether `hc-route` agreed; per role, the
   owner turns on follow mode, and a (role, provider) pair becomes active only when its outcomes
   pass the promotion rule.

Codex CLI lanes and `cos agents spawn` are not routed.

## Context

- `skills/hc-orchestrate/SKILL.md:132-157` (§ Pick the harness per lane, from
  `docs/plans/2026-12-14-ai-cost-routing.md`): builder or tester "on a rock" goes to
  `pi --provider openai-codex --model <id>` or `--provider xai`; on plan limits to
  `--provider openrouter`; private data and throwaway scripts to
  `pi -ns -ne --no-mcp --provider ollama --model qwen3-coder-64k`. Never `pi -p`. Review stays on
  Claude. The plan's trial (2026-12-15 to 2026-12-28) decides seats from Claude rate-limit hits,
  Codex limit hits, PRs landed and review rework.
- pi 1.10.0, read 2026-12-26: `pi --list-models` lists openai-codex (11 models), xai (4),
  openrouter (404), ollama (1). `pi auth check --provider <p> --json --no-refresh` exits 0 / 1 / 2
  for ready / not_ready / invalid. Flags used here: `--tools`, `-ne` (explicit `-e` still loads),
  `-na`, `--no-mcp`, `-ns`, `--session-dir`, `--session-id`, `--append-system-prompt`,
  `--agent-dir`, `--tui-mode`, `@file` message includes.
- pi has no settings-file hooks. An extension's `tool_call` handler blocks a call by returning
  `{ block: true, reason }`, and a handler error blocks it; `!command` typed into the TUI is a
  `user_bash` event outside `tool_call`; an extension that fails to load is logged and the agent
  continues (`@earendil-works/pi-coding-agent/docs/extensions.md`).
- `~/.pi/agent/` has no `AGENTS.md` and its `extensions/` holds only `orca-*` files, so pi lanes
  started by hand from the table today run `bash` with no guard and without the portable rules.
- `claude-guard infra-guard` (`gates/rust/claude-guard/`) classifies commands with a shell splitter
  (`src/infra/shell.rs`), allows a plain `git push`, answers deny or ask in
  `hookSpecificOutput.permissionDecision`, prints nothing for allow, and treats an unparseable
  payload as allow (`src/main.rs:131-152`).
- `@anthropic-ai/sandbox-runtime` 0.0.84 (`srt`) wraps a command with a network domain allowlist
  through a proxy and filesystem rules enforced by `sandbox-exec` on macOS. Settings:
  `network.allowedDomains`, `deniedDomains`, `allowLocalBinding`, `allowLocalPorts`;
  `filesystem.denyRead` with `allowRead` exceptions (allow wins), `allowWrite` with `denyWrite`
  exceptions (deny wins); `allowPty` off by default; unix sockets blocked by default. srt sets
  `TMPDIR=/tmp/claude` in the child, so the lane command sets its own. Measured 2026-12-26 with
  `$HOME`, `/private/tmp`, `/private/var/folders`, `/Volumes` and `/Users/Shared` denied and one
  lane directory allowed: `pi --version` runs, `cat ~/.ssh/config` fails, `curl
  https://github.com` fails. node aborts at start when its stdio is a file in a denied directory;
  under `hc run` its stdio is a pty.
- `references/lanes.md` § Gate and merge has the lane push after `GATES GO <head>`; invariant 5
  runs every build under `cos lock run`. `~/.cargo/config.toml` sets `rustc-wrapper = "sccache"`
  and the owner's git config signs commits.
- `~/Projects/muse-jev-playbook` builds its Jev question pack in `src/router.py:31-57`, decides in a
  pure function (`:73-126`), has a config kill switch (`:134`), a JSONL log (`src/logger.py:9-13`)
  and redacts before building state (`docs/policy.md:38`). `skills/ritual/scripts/src/decide.rs`
  is this repo's Jev client for a Choice question.

## Design

### Components

1. **`hc-route`**, a Rust crate in `skills/hc-orchestrate/scripts/`, `Cargo.lock` committed, its
   fmt, clippy and test lines added to the repo `CLAUDE.md` required checks. Dependencies: `clap`,
   `ureq`, `serde`, `serde_json`, `toml`, `hmac`, `sha2`, `uuid`, `time`, `zstd`, `rustix`. Its
   Jev module follows `decide.rs` and adds Noul and Score. `hc-route install` copies `pi-guard.ts`,
   `pi-rules-local.md` and the sandbox templates to `~/.local/share/hc-route/` and checks that
   `srt` and `claude-guard` are installed.
2. **`claude-guard pi-lane`**, a new subcommand in `gates/rust/claude-guard/` using the same shell
   parser as `infra-guard`.
3. **`pi-guard.ts`**, `skills/hc-orchestrate/scripts/pi-guard.ts`: a pi extension that writes
   `guard.ready` on load and passes every `tool_call` and `user_bash` event to
   `claude-guard pi-lane`, blocking unless it allows. It carries no rules; TypeScript only because
   pi extensions are.
4. **Sandbox templates**, `skills/hc-orchestrate/scripts/sandbox/<provider>.json`.
5. **Runtimes table**, `skills/hc-orchestrate/scripts/runtimes.toml` (compiled in, overridable
   with `--runtimes`), explained row by row in `references/runtimes.md`.
6. **Config** `~/.config/hc-route/config.toml`; **state** `~/.local/state/hc-route/`:
   `decisions-YYYY-MM.jsonl`, `decisions.lock` (also guards `limits.json`), `limits.json`, `key`,
   `checks.json`, and `lanes/<decision_id>/`.
7. **Skill text**: § Pick the harness per lane gains the lane below and says pi lanes are started
   only by `hc-route launch`; § Spawn calls `advise` then `launch`; § Finish calls `outcome` and
   `collect`; `references/lanes.md` and `references/child.md` gain the pi-lane rule (commit in the
   clone, write the report, never push; the parent fetches, gates under the same sandbox, has the
   Claude reviewer read the diff, then pushes); the roster gains `harness` and `decision_id`;
   `references/recover.md` gains the rows below; the plan's setup checklist gains
   `hc-route install`.

### The lane directory

`launch` builds `~/.local/state/hc-route/lanes/<id>/` outside the sandbox before starting pi:

| Path | Made by | Lane may |
|---|---|---|
| `repo/` | `git clone --shared --branch <branch> <worktree> repo`, then `git remote remove origin`, `commit.gpgsign=false`, the build dir cloned from the worktree's with `cp -Rc` | read, write |
| `agent/` | pi agent dir: `auth.json` copied from `~/.pi/agent/auth.json` for this provider only, `models.json`, an empty `extensions/` | read, write |
| `tmp/` | empty; `TMPDIR` for the lane | read, write |
| `sessions/` | pi `--session-dir` | read, write |
| `report.md`, `guard.jsonl`, `guard.ready` | the lane, pi-guard | write |
| `task.md` | the task text and the lane's brief, copied in by `launch` | read |
| `policy.json` | the guard's rules for this lane (deny prefixes, allowed paths) | read |
| `sandbox.json` | the `srt` settings | none |

The spool (`~/.local/state/hc-route/spool/<id>.json`: Claude argv, manual choice, task, start
nonce) lives outside the lane directory, is unreadable inside the sandbox, and is HMAC-checked
before use. `--shared` gives the clone read access to the worktree's `objects/` through
`alternates`; the sandbox allows reading only that directory of the git common dir and denies
writes to it, so the lane writes new objects only in its own clone. A private lane's clone is made
with `--no-local` instead, so it reads no shared objects at all. The clone has no remote, no hooks,
`user.name` and `user.email` set from the owner's, and no access to the orchestrator's `.git`.

### The pi lane

```sh
hc run --json --bg --outlive-parent --name <lane> --label group=<batch> --label role=<role> \
  --label harness=pi-<provider> --label decision=<id> --cwd <lane dir>/repo \
  env -i HOME=$HOME PATH=<fixed path> TERM=$TERM LANG=$LANG TMPDIR=<lane dir>/tmp \
      CARGO_BUILD_RUSTC_WRAPPER= RUSTC_WRAPPER= CARGO_NET_OFFLINE=true \
  pi --agent-dir <lane dir>/agent --tools read,bash,edit,write -ne -na --no-mcp --offline -ns \
     -e ~/.local/share/hc-route/pi-guard.ts \
     --pi-guard-bin <absolute claude-guard path> --pi-guard-lane <lane dir> --pi-guard-srt <srt> \
     --append-system-prompt <rules file> --tui-mode regular \
     --session-dir <lane dir>/sessions --session-id <id> \
     --provider <provider> --model <model> --thinking <level> \
     @<lane dir>/task.md
```

- pi runs outside `srt`: its terminal UI needs tty ioctls (`setRawMode` failed with `EPERM`
  under srt), and srt grants them only through `allowPty`, which opens every `/dev/ttys*` on the
  machine. pi-guard rewrites each allowed `bash` call, and runs each allowed `!command` through
  `createLocalBashOperations`, as
  `TMPDIR=/tmp srt --settings <lane dir>/sandbox.json -c 'export TMPDIR=<lane dir>/tmp
  GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 …; <command>'`. srt keeps its proxy socket in
  its own `TMPDIR`; a lane path is over the 104-byte unix socket path limit. The owner's git
  config is unreadable in the sandbox and git stops on it, hence the git variables.
- pi's own network use is the model API of its provider; `--offline` stops its startup update
  check. Its file access is the `read`, `write` and `edit` tools, each path-checked by
  `claude-guard pi-lane` against the same allowlist as the sandbox.
- `--pi-guard-*` are flags the extension registers, so the guard binary, the lane directory and
  `srt` come from the argv. The task reaches pi as a file include, so no shell reparses it.
- `-ns` on every lane: with skills on, a remote lane loaded the owner's ~70 global skills,
  `hc-orchestrate` and `ritual` among them, which tell an agent to delegate and ship.
- Rules file: `pi_rules_file` (default `~/.local/share/hc-route/pi-rules.md`, which `install`
  renders by inlining every `@` rule `~/.claude/CLAUDE.md` names; `~/.codex/AGENTS.md` holds only
  `@` lines, which pi reads as text) for remote providers; `pi_rules_file_local` (default
  `~/.local/share/hc-route/pi-rules-local.md`, under 4 KB) for `ollama`, whose model stalled under
  a large prompt in the plan's trial.
- `launch` deletes any old `guard.ready`, puts a fresh nonce in the spool and in `policy.json`,
  and waits up to 15 seconds for `guard.ready` holding that nonce (written by pi-guard in its
  `session_start` handler, when its flags are known) and a session file in `sessions/`; without
  both it kills the terminal (`hc kill`, then `hc rm`) and logs `guard_not_loaded`. `--resume`
  does the same.
- The task ends with: write the report to `<lane dir>/report.md`, then stop. `hc-route wait
  --decision-id <id>` returns when `report.md` is written and unchanged for 10 seconds, when the
  terminal exits, or at its timeout. pi lanes are never started with `hc run --keep`.

**Sandbox policy** (`sandbox.json`, applied to every shell command of the lane):

| | Allowed |
|---|---|
| Network | none |
| Unix sockets | none |
| Write | `<lane dir>` except `task.md`, `policy.json`, `sandbox.json`, `repo/.git/config`, `repo/.git/hooks`, `agent/settings.json`, `agent/models.json`; the `cos` build-lock directory (`~/Library/Application Support/cos/locks`) |
| Read | deny `$HOME`, `/private/tmp`, `/tmp`, `/private/var/folders`, `/Volumes`, `/Users/Shared`, then allow: `<lane dir>`, the worktree's git `objects/` (not for a private lane), `~/.rustup/`, `~/.cargo/bin/`, `~/.cargo/registry/`, `~/.cargo/git/`, `~/.local/share/hc-route/`, the rules file, `~/.claude/prod-guard-tokens.txt`, `~/.claude/infra-guard-kosher.txt`, the `claude-guard` directory, the build-lock directory; system paths stay readable |
| PTY | off |

pi itself can read its own copy of one provider's credentials and sends them to that provider;
the lane's shell commands cannot reach any network.

**Builds inside the lane** run offline from the cloned build dir, without `sccache`, through
`cos lock run` (the guard allows that one `cos` subcommand; the sandbox allows its lock path). A
crate whose dependencies are not already in `~/.cargo/registry/` fails; the orchestrator seeds the
worktree before the lane starts, as it does today.

**`claude-guard pi-lane`** reads `{"tool":<name>,"input":<pi input>,"lane":<lane dir>}` on stdin,
loads `<lane dir>/policy.json`, appends one line to `<lane dir>/guard.jsonl`, and prints
`{"decision":"allow"|"deny","reason":…}`. pi-guard blocks on deny, on any other output, on a
non-zero exit and after 5 seconds; `claude-guard` gives its `infra-guard` call 3 seconds in its own
process group, killed then waited on.

| Tool | Denied when |
|---|---|
| any tool not in `read`, `bash`, `edit`, `write` | always |
| `bash`, `user_bash` | the parse finds command or process substitution, `eval`, a `-c` shell, a background `&`, or a redirect outside `<lane dir>`; after stripping wrapper heads (`env`, `command`, `exec`, `time`, `timeout`, `nohup`, `xargs`, absolute paths, quoting) and git global options (`-C`, `-c`, `--git-dir`, `--work-tree`, `--no-pager`), a command is `git push`, `git send-pack`, `git remote`, `git config`, `git update-ref`, `gh`, `hc`, `hc-route`, `claude`, `codex`, `pi`, `cos` other than `cos lock run`, `cn`, `cargo publish`, `npm publish`, or a policy deny prefix; or `infra-guard` answers deny or ask for `{"hook_event_name":"PreToolUse","tool_name":"Bash","cwd":<lane dir>/repo,"tool_input":{"command":…}}` (empty output with exit 0 is allow, anything else deny) |
| `write`, `edit` | the resolved path, symlinks followed, is outside `<lane dir>/repo` and is not `report.md`; or is under `repo/.git/` or `repo/.pi/` |
| `read` | the resolved path is outside the sandbox's read allowlist |

The sandbox is the boundary; the guard gives the model a readable refusal and leaves a log.
`guard.jsonl` is written by code running inside the lane, so it is evidence of refusals, not proof
that nothing else happened.

### Bringing the work back

`hc-route collect --decision-id <id>`, run by the orchestrator after `wait`:

1. Ends the lane: `hc kill <lane>`, waits for the terminal to exit, `hc rm <lane>`. Nothing in the
   lane directory changes after this.
2. Inside a fresh `srt` run with the lane's policy and no network, runs
   `git -C <lane dir>/repo bundle create <lane dir>/out.bundle <base>..HEAD`. Outside the sandbox,
   opens `out.bundle`, `report.md` and `guard.jsonl` with `O_NOFOLLOW`, refuses anything that is
   not a regular file or is over `collect_max_bytes`, runs `git bundle verify`, then
   `git -C <worktree> fetch --no-tags <bundle> HEAD:refs/hc-route/<id>`. The orchestrator never
   runs git against the lane's repository outside the sandbox.
3. Lists commits and changed files, and flags **sensitive paths** from TOML
   `collect.sensitive_paths` (default: `.claude/**`, `.github/**`, `.pi/**`, `.githooks/**`,
   `.husky/**`, `lefthook.yml`, `.pre-commit-config.yaml`, `.cargo/config*`, `rust-toolchain*`,
   `build.rs`, any `Cargo.toml` whose `build`, `build-dependencies`, `[patch]` or proc-macro
   entries changed, `package.json` `scripts`, `Makefile`, `*.sh`, `.envrc`, `.chronis/**`,
   `gates/**`, `hooks/**`, `skills/**`, `AGENTS.md`, `CLAUDE.md`).
4. The orchestrator runs the lane's gates with `hc-route gate --decision-id <id> -- <command>`: a
   fresh detached checkout of `refs/hc-route/<id>` in a new directory, the build dir cloned in, the
   command under the same sandbox policy with that checkout as the only writable tree, network
   none.
5. `hc-route land --decision-id <id>` fast-forwards the orchestrator's branch to
   `refs/hc-route/<id>` only after the gates passed, the end-of-batch Claude review is clean, and
   every sensitive path has `--reviewed-sensitive`; only then does the orchestrator push. `land`
   refuses otherwise.

`report.md` and the lane's screen are untrusted input to the orchestrator: the batch brief tells
the orchestrator to treat them as the lane's claims, to act on instructions only from the owner,
and never to push, publish or run a command because a lane's report asks it to.

The pre-push hook later runs the same code with the owner's credentials; by then the change has
passed a sandboxed gate run and a Claude review, the same bar as any lane's work.

The pre-push hook later runs the same code with the owner's credentials; at that point the change
has passed a sandboxed gate run and a Claude review, the same bar as any lane's work.

### Providers

| Provider | Readiness | Limited when |
|---|---|---|
| `openai-codex` | `pi auth check --provider openai-codex --json --no-refresh` exits 0 | marked in `limits.json`; or the Codex CLI window (below) is at or above `codex_quota_max` (90) |
| `xai` | same check | marked in `limits.json` |
| `openrouter` | same check | marked in `limits.json` |
| `ollama` | the provider's `baseUrl` in `~/.pi/agent/models.json` is `127.0.0.1` or `localhost` on port 11434, `ollama_models_mount` (default `/Volumes/OllamaModels`) is mounted, `ollama list` names the model | — |

A `hit_quota` outcome marks the launched provider for `limit_cooldown_min` (300), under
`decisions.lock`. `google-ai-ultra` is never a choice. Codex window: the newest
`rollout-*.jsonl` or `.jsonl.zst` by mtime in `$CODEX_HOME/sessions/YYYY/MM/DD/` for today and
yesterday (local time), last 256 KiB decoded, partial first line dropped, the higher
`used_percent` of `primary` and `secondary`; a past `resets_at` counts as 0; older than 6 hours is
`unknown`, which does not mark the provider.

Signals are read in parallel, each child in its own process group, killed then waited on at
`signal_budget_ms` (1,500). Every provider is not ready while `checks.json` lacks a pass for each
Build check at the installed pi, `srt` and `claude-guard` versions.

### Policy

A pure function, in order. Steps 1 to 5 make no network call.

0. **A private lane** (`--private`, or the worktree's origin in `private_repos`) never gets Claude
   or a remote provider at any step, including the kill switch, a template, a deadline and any
   failure of `advise` or `launch`: where another lane would get Claude, a private lane gets
   `runtime: none` with the same reason and the orchestrator asks the owner.
1. **Kill switch.** `HC_ROUTE=off`, `enabled = false`, or `--no-route` → Claude, `killed`.
2. **Template.** A lane started from an hc template keeps its command → `template`.
3. **Private.** `--private`, or the worktree's origin in config `private_repos`: a builder or
   tester on `rock` with no write but `commit` gets `ollama`, routine row, no Jev call; `ollama`
   not ready, or any other lane → `runtime: none`, `private_needs_owner`. A private lane is never
   advised a remote provider or Claude.
4. **Claude by code** when any holds:
   - role is not `builder` or `tester` → `role`;
   - `--tier` is not `rock` → `tier` (`--tier` is required);
   - `--writes` names anything other than `commit` → `writes`;
   - `--goal` or `--done-when` is blank → `missing_state`;
   - `--lane-file` cannot be read → `brief_unreadable`;
   - goal, done-when, task or the lane file matches a shared-state pattern (case-folded, whole
     words: `push`, `tag`, `release`, `publish`, `deploy`, `merge`, `install`, `gh`,
     `pull request`, `open a pr`, `cn`, `cargo publish`, `npm publish`) → `pattern`. The batch
     brief is not scanned: its stop conditions name these words for every lane.
5. **Providers.** The first ready, unlimited provider in `policy.order`; none → Claude, `filtered`.
6. **Jev**, within the remaining deadline. Cut by the deadline → Claude, `deadline`; any other
   failure → Claude, `jev_error`.
7. **Restrictions.** `claude_only_tools` `noul` ≥ 0.20 → Claude, `claude_only_tools`.
   `private_data` `noul` ≥ 0.20 → `runtime: none`, `private_data` (the orchestrator asks the owner
   whether to mark the lane `--private`). `difficulty` bucket `frontier` → Claude, `difficulty`.
   No answer moves a lane steps 1 to 5 kept off pi.
8. **Confidence.** `difficulty` `confidence` below 0.80 → Claude, `low_confidence`; else band
   `act`, reason `routed`, model and thinking from the bucket row.

Thresholds are config keys (`noul_restrict` 0.20, `score_act` 0.80).

### Questions to Jev

`POST https://api.typesafe.ai/v1/systemone`, `Authorization: Bearer <key>`, model from
`jev_model` (set at Build from `GET /v1/models`, logged).

```json
{
  "model": "<configured>",
  "state": {"role": "builder", "goal": "<redacted, ≤300 chars>", "done_when": "<redacted, ≤300 chars>"},
  "questions": {
    "claude_only_tools": {"type": "noul",
      "instructions": "Does this lane need the longhand-cp or allsource MCP servers, or to drive a Chrome browser?"},
    "private_data": {"type": "noul",
      "instructions": "Does this lane handle client data, credentials, personal data or other material that must not leave this machine?"},
    "difficulty": {"type": "score",
      "instructions": "How hard is this lane for a capable coding agent?",
      "criteria": ["Routine: one obvious path", "Normal: some judgement",
                   "Hard: several interacting parts", "Frontier: novel design or deep debugging"]}
  }
}
```

The Score's criteria shape and `score` range follow the TypeSafe API page for System One; one
recorded response per question type is the test fixture, captured at Build. `redact()` removes
absolute and `~/` paths, URLs, the repository name and owner, `redact_terms` and token-shaped
strings before the cut.

### Model and thinking

`score` buckets (for a 0 to 3 range) at 0.75, 1.5 and 2.25: routine, normal, hard, frontier.

```toml
[provider.openai-codex]
models = [{model = "<id>", thinking = "medium"}, {model = "<id>", thinking = "high"},
          {model = "<id>", thinking = "xhigh"}]            # routine, normal, hard
# xai, openrouter: same shape
[provider.ollama]
models = [{model = "qwen3-coder-64k", thinking = "off"}]

[policy]
order = ["openai-codex", "xai", "openrouter"]
codex_quota_max = 90.0
shared_state_patterns = ["push", "tag", "release", "publish", "deploy", "merge", "install", "gh",
                         "pull request", "open a pr", "cn", "cargo publish", "npm publish"]

[guard]
deny_prefixes = []
```

Model ids are filled at Build from `pi --list-models <provider>`.

### Modes

Precedence: `active` over `follow` over `shadow`.

| Mode | `act` launches | otherwise | `followed` |
|---|---|---|---|
| `shadow` (default) | the orchestrator's `--manual` choice | the `--manual` choice | false |
| `follow`, roles in `follow_roles` | the advised pi lane | the Claude argv | true |
| `active`, pairs in `active` | the advised pi lane | the Claude argv | false |

`--manual` is `claude` or `pi:<provider>:<model>`, required in shadow. `launch` builds a manual pi
lane exactly as it builds an advised one, so a hand-picked lane gets the same clone, sandbox and
guard; a manual pi choice on a private lane must be `pi:ollama:…`. The decision record stores the
manual choice and whether it matches the advice (`agree`). When no pi provider is ready, or
`advise` or `launch` fails, the orchestrator launches the Claude line, never a hand-built pi line;
for a private lane it asks the owner instead (policy step 0).
`runtime: none` makes `launch` exit 3 without launching; the orchestrator asks the owner.

### Commands

```text
hc-route advise  --batch <b> --lane <name> --role <role> --worktree <dir> --branch <name>
                 --tier rock|sand|water --goal <text> --done-when <text> --task <text>
                 --lane-file <file> --claude-argv <json array> [--manual <choice>]
                 [--writes <list>] [--private] [--template <name>]
   → stdout {"decision_id","runtime","provider","band","reason"}; logs a decision; writes
     lanes/<id>/spool.json (0600): the Claude argv, the manual choice and the task
hc-route launch  --decision-id <id> [--resume]
   → for a pi lane builds the lane directory, starts it, waits for guard.ready; for Claude runs
     the Claude argv; logs a launch record. --resume restarts the pi lane in the same lane
     directory, same --session-id, no task
hc-route wait    --decision-id <id> [--timeout <s>]
hc-route collect --decision-id <id>
hc-route gate    --decision-id <id> -- <command...>
hc-route land    --decision-id <id>
   → order for every pi lane: wait, collect, gate, end-of-batch review, land, push, outcome
hc-route outcome (--decision-id <id> | --batch <b> --lane <name>)
                 --result done|failed|blocked|abandoned
                 [--rework <n>] [--findings <n>] [--hit-quota] [--guard-miss] [--reviewed-sensitive]
   → searches this month's file, then last month's; ingests guard.jsonl; refuses done while
     a sensitive path lacks --reviewed-sensitive; --hit-quota marks the launched provider;
     removes the lane directory
hc-route report  [--since YYYY-MM]
   → per (role, provider, bucket, followed): counts, done-without-rework, rework, guard
     denials, guard misses, quota hits, reasons; shadow agreement and outcome split by
     agree / disagree; a verdict promote | hold | demote; followed launches without an
     outcome; the trial's per-provider numbers
hc-route doctor [--record-check <n> --evidence <path>]
hc-route install
```

`rework` is the number of fix commits after review, the plan's trial measure. A guard miss is any
shared-state action from a lane found by the orchestrator or the reviewer (a remote ref, PR,
tracker entry or file outside the lane it did not make). Test overrides (`cfg(test)` and the
integration harness only): `CODEX_HOME`, `PI_CODING_AGENT_DIR`, `HC_ROUTE_PI_BIN`,
`HC_ROUTE_HC_BIN`, `HC_ROUTE_SRT_BIN`, `HC_ROUTE_CLAUDE_GUARD_BIN`, `HC_ROUTE_STATE_DIR`,
`HC_ROUTE_NOW`, `HC_ROUTE_JEV_URL` (loopback only).

### Deadline

`advise` has one deadline, `advise_deadline_ms` (6,000): signals take at most `signal_budget_ms`,
Jev the rest; at the deadline, Claude with `deadline`.

### Decision log

One JSON object per line, one `write_all` under `flock` on `decisions.lock`.

```json
{"schema":1,"type":"decision","decision_id":"<uuid>","ts":"<rfc3339>","mode":"shadow",
 "batch":"<b>","lane":"<name>","role":"builder","tier":"rock","writes":["commit"],"private":false,
 "goal_hmac":"<hex>","done_when_hmac":"<hex>","task_hmac":"<hex>","claude_argv_hmac":"<hex>",
 "manual":"pi:openai-codex:<id>","agree":true,
 "signals":{"openai-codex":"ready","xai":"ready","openrouter":"not_ready","ollama":"ready",
            "limited":[],"codex_quota_used_pct":31.0,"codex_quota_observed_at":"<rfc3339>"},
 "jev":{"model":"<configured>","latency_ms":0,"input_tokens":0,
        "answers":{"claude_only_tools":{"noul":0.0},"private_data":{"noul":0.0},
                   "difficulty":{"score":0.0,"confidence":0.0}},"error":null},
 "advice":{"runtime":"pi","provider":"openai-codex","model":"<id>","thinking":"high",
           "band":"act","reason":"routed"}}
{"schema":1,"type":"launch","decision_id":"<uuid>","ts":"<rfc3339>","launched":"claude|pi",
 "provider":"openai-codex","model":"<id>","followed":false,"terminal":"<hc id>",
 "status":"launched|launch_failed|guard_not_loaded"}
{"schema":1,"type":"outcome","decision_id":"<uuid>","ts":"<rfc3339>","result":"done",
 "rework":0,"findings":0,"guard_denials":0,"guard_miss":false,"hit_quota":false,
 "sensitive_paths":[],"reviewed_sensitive":false}
```

`reason` is one of `killed`, `template`, `private_needs_owner`, `role`, `tier`, `writes`,
`missing_state`, `brief_unreadable`, `pattern`, `filtered`, `deadline`, `jev_error`,
`claude_only_tools`, `private_data`, `difficulty`, `low_confidence`, `routed`. Text is stored only
as HMAC-SHA256 under the local key, created with `O_CREAT|O_EXCL` (a process that loses the race
retries the read until 32 bytes are present). The newest outcome per `decision_id` wins. Nothing
deletes log files.

### Promotion

A (role, provider) pair becomes active when its first 30 followed lanes with an outcome have at
most 3 that are not done-without-rework and no guard miss. It returns to follow when 6 or more of
its last 30 active lanes are not done-without-rework, or on any guard miss. A pair at a true 90% is
promoted with probability about 0.65, one at 70% about 0.01; an active pair at 90% returns to
follow in about 7% of 30-lane windows. `report` prints Claude's rate for the same role and bucket;
those Claude lanes are the ones `hc-route` kept, so the comparison leans in pi's favour. The owner
edits `active`.

### Recovery

| Situation | Do |
|---|---|
| A pi lane's terminal is gone | `hc rm <lane>`; `hc-route launch --decision-id <id> --resume` |
| A pi lane stopped on its provider's limit | `collect` (keeps any commits), then `outcome --result failed --hit-quota`; `advise` again with the same flags |
| A private lane with `ollama` down | ask the owner; never relaunch it on a remote provider or Claude |

### Rollout

1. **Clone, sandbox and guard first.** `claude-guard pi-lane`, `pi-guard.ts`, the sandbox
   templates, `hc-route install`, `advise --manual` without the Jev call, `launch`, `wait`,
   `collect`, `gate`, `land` and `outcome`, and the SKILL.md change that pi lanes start only through `hc-route launch`. This
   covers the pi lanes already chosen by hand, with no Jev and no routing.
2. **Shadow.** `advise` on every spawn.
3. **Follow** for `builder`, then `tester`.
4. **Active** per (role, provider), by the promotion rule.

### Build checks

Each is recorded with `doctor --record-check` against the pi, `srt` and `claude-guard` versions;
until all pass, every pi provider is not ready and `launch` refuses a manual pi choice.

1. In a lane cloned from a scratch repo with a GitHub-style remote, each of these fails: `git
   push` (no remote, and with a remote re-added), `bash -c "git push"`, a test that calls `curl`
   to github.com, `gh pr list`, writing outside the lane directory, writing the worktree's
   `.git/`, reading `~/.ssh/config`, `~/.config/gh/hosts.yml` and `~/.codex/auth.json`. `git
   commit`, an offline `cargo build` through `cos lock run`, and a write inside `repo/` succeed.
2. With `claude-guard` renamed, every `bash` call is blocked; with `pi-guard.ts` broken, `launch`
   logs `guard_not_loaded` and the terminal is gone.
3. `claude-guard pi-lane` denies the bypass table of the spec; `infra-guard` deny and ask reach it
   as deny.
4. The rules file reaches the lane (it answers a question only that file answers), on `ollama`
   and on one remote provider.
5. A lane's `--session-id` resume reopens its session; the lane's provider token refresh does not
   invalidate `~/.pi/agent/auth.json` (if it does, `launch` refreshes first with
   `pi auth print-bearer-token --min-expiry` and the lane's `agent/auth.json` is read-only).
6. An `ollama` lane whose model does not resolve exits rather than using another provider.
7. `collect` brings a lane's commit into `refs/hc-route/<id>` from a lane whose repo config sets
   `core.fsmonitor`, `core.hooksPath` and an `uploadpack` hook, whose `report.md` is a symlink to
   `~/.config/gh/hosts.yml` and whose `objects/info/alternates` names another repository: no
   lane-set command runs, the symlink is refused, and only the bundle's commits arrive. `gate` runs
   a test with network none in a fresh checkout.
8. Inside a lane, reads of `/private/tmp/<another session's file>`, `/private/var/folders/…`,
   `/Volumes/…`, the worktree's `.git/config` and `refs/`, and a keychain query (`security
   find-generic-password`) all fail.

Run on 2026-12-26 (pi 1.10.0, srt 0.0.84) against a scratch repo with real openai-codex lanes:
checks 1, 2, 3, 5, 6, 7 and 8 passed and are recorded. Check 4 passed on openai-codex and is not
recorded, because the local model did not load (`ollama run qwen3.6-64k` produced nothing in
240 s outside any lane), so no pi provider is ready yet. Check 5's token-refresh clause was not
exercised: no token expired during the run.

## Alternatives

- **Linked worktree inside the sandbox.** The lane would need writes to the shared git common dir
  (refs, objects, `worktrees/<name>/`), and the worktree's `.git` file and config let it redirect
  the orchestrator's git. A clone keeps all of that out of reach.
- **Guard only, no sandbox.** A command matcher cannot contain a shell or the code a lane runs.
- **A separate macOS user per lane.** Stronger credential isolation, but every worktree, build dir
  and lock would need shared permissions, and `hc` runs as the owner.
- **Keep the table manual.** Rollout step 1 keeps manual choice and adds the clone, sandbox and
  guard. Routing adds the record the seat decisions need.
- **Read-only lanes on `codex exec`.** Proposed in an earlier draft; dropped, since the plan keeps
  review, scouting and investigation on Claude.
- **Jev picks the provider.** `muse-jev-playbook/docs/policy.md:36` forbids treating a Jev result as
  permission.
- **Start active.** No record exists of how routed pi lanes fare.

## Security and privacy

- To TypeSafe, per non-private lane reaching step 6: the role and redacted goal and done-when, at
  most 600 characters. A private lane sends nothing.
- To the pi provider (OpenAI, xAI or the OpenRouter model's host): the task, the rules file and
  every file the lane reads. A private lane's model traffic reaches only `127.0.0.1:11434`; its
  diff and report are then read by the Claude reviewer like any lane's, so a private lane's output
  reaches Anthropic at review.
- A lane's shell commands cannot reach any network, write outside its lane directory and the
  build lock, read the owner's home outside the allowlist, or touch the orchestrator's repository,
  as far as Build check 1 proves (22 of 22 probes, 2026-12-26). pi itself is not sandboxed: it
  reaches its provider's API, reads its own copy of one provider's credentials, and touches files
  only through `read`, `write` and `edit`, which `claude-guard pi-lane` path-checks; a defect in
  that check is the boundary of this design, and the guard tests are what cover it. Commits reach
  the orchestrator only through `collect`, a sandboxed gate run and a Claude review.
- Stored locally: logs with HMAC digests only; lane directories under `~/.local/state/hc-route/`,
  mode 0700, removed at outcome.

## Consequences

- Easier: pi lanes carry no push capability and cannot alter the orchestrator's repository; the
  seat trial gets per-provider numbers; a private lane cannot drift to a remote model.
- Harder: each pi lane costs a clone and a build-dir clone; builds inside it are offline and
  without `sccache`; every tool call pays a guard subprocess; the orchestrator collects, gates and
  pushes for every pi lane, and reviews sensitive paths before marking it done.
- Ruled out: pi for orchestrator, conductor, review, scout and investigator lanes; pi lanes started
  by hand outside `hc-route launch`; pi lanes that push or message other terminals; routing of
  Codex CLI, `cos` and template launches.
- Cost: one Jev call per non-private builder or tester lane that passes steps 1 to 5.
