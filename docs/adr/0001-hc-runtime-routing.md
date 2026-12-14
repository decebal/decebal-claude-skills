# 0001. Route read-only hc-orchestrate lanes to Codex, shadow first

Date: 2026-12-14. Status: proposed.

## Decision

`hc-orchestrate` gains a routing step at spawn time. A Rust binary, `hc-route`, decides in code
whether a lane may run on Codex CLI instead of Claude Code. In version 1 only read-only lanes
(scout, investigator, reviewer) that need no build are eligible, and they run as
`codex exec -s read-only` with approvals off, which asks nothing and, once a Build check proves it
under the real Codex rules, cannot commit or push. When code allows Codex,
Jev (TypeSafe System One) answers three questions about the lane, used only to choose between the
two and to pick model and effort; no answer can make Codex eligible. `hc-route launch` starts the
lane with `hc run` and logs the advice, the launch and, later, the outcome. The tool ships in
shadow mode, where Claude is launched as today. Codex outcomes come from a follow mode that the
owner turns on per lane kind, and a kind becomes active only when those outcomes pass the
promotion rule. Writing lanes (builder, tester), pi and `cos agents spawn` are out of version 1.

## Context

- `skills/hc-orchestrate/SKILL.md` § Spawn and `references/lanes.md` § Launch start every lane as
  `claude --permission-mode <mode>`; `references/recover.md` § 4 resumes with `claude --resume`.
  Read-only roles edit nothing and run in the primary checkout or the worktree they review
  (`SKILL.md`, Fan-out and Build the environment). Every lane carries `--label group=<batch>` and
  `--label role=<role>`; the batch close-out sweeps by label.
- On 2026-12-10 the Claude weekly limit stopped a workflow and a background eval mid-run. Codex's
  weekly window had itself been full that morning (`rate_limits.primary.used_percent` 100.0 until
  its reset at 12:32Z) and read 8.0 by 17:30Z, and 31.0 on 2026-12-14. The two limits are
  independent, so a lane that can run on either keeps running when one is spent.
- Codex CLI 0.172.0 (`~/.local/bin/codex`). `codex exec` runs non-interactively and exits when done;
  `-s read-only` confines model-run commands; `-o <file>` writes the agent's last message to a
  file; `exec resume` accepts no `-s`. `--trust`, `--dangerously-bypass-hook-trust` and
  `--dangerously-bypass-approvals-and-sandbox` exist and are never passed. Per
  `docs/plans/2026-09-30-codex-parity.md`: an untrusted project loads no project `AGENTS.md`, each
  hook definition needs a one-time trust review, and `~/.codex/rules/default.rules` allows
  `git push`. `hc --skill`: Codex must run with `--no-daemon` under hc.
- pi 1.10.0 has no credentials (`pi --list-models` prints "No models available") and no hooks.
  `cos agents spawn` is network-less and its queue has no machine-readable output. Neither can take
  load off a Claude limit today.
- `~/Projects/muse-jev-playbook` routes chat requests with one Jev call (`src/router.py:31-57`), a
  pure decision function (`:73-126`), a config kill switch (`:134`), a JSONL log
  (`src/logger.py:9-13`) and redaction before the state is built (`docs/policy.md:38`). Its
  documented 0.80 / 0.50 bands are not in its code, and it has no outcome record and no fallback
  when the call fails. `skills/ritual/scripts/src/decide.rs` is this repo's Jev client for a
  Choice question (endpoint, key from `TYPESAFE_API_KEY` then `~/.config/typesafe/key`, timed
  `ureq` call).

## Design

### Components

1. **`hc-route`**, a Rust crate in `skills/hc-orchestrate/scripts/` with `Cargo.lock` committed and
   its fmt, clippy and test lines added to the repo `CLAUDE.md` required checks in the same change.
   Its Jev module follows `decide.rs` (same endpoint, same key lookup) and adds Noul and Score; skill
   crates stay independent, so it is not shared by path.
2. **Runtimes table**, `skills/hc-orchestrate/scripts/runtimes.toml`, compiled in with
   `include_str!`, overridable with `--runtimes <file>`. `references/runtimes.md` explains each
   row; a test fails when a runtime in the TOML has no section there.
3. **Config**, `~/.config/hc-route/config.toml`, optional; every key has a default.
4. **State**, `~/.local/state/hc-route/`: `decisions-YYYY-MM.jsonl`, `decisions.lock`, and `key`
   (32 random bytes, mode 0600, created on first run) for keyed digests.
5. **Skill text**: § Spawn calls `hc-route advise` then `hc-route launch`; § Finish calls
   `hc-route outcome`; the roster in `references/environment.md` gains `runtime` and
   `decision_id`; `references/recover.md` gains two rows (below); `references/child.md` notes that
   a Codex lane's report is its findings file, written by the Codex CLI, and its status is its exit.

### Codex lanes

| | Value |
|---|---|
| Roles | scout, investigator, reviewer |
| Launch | `hc run --json --bg --outlive-parent --name <lane> --label group=<batch> --label role=<role> --label decision=<id> --cwd <cwd> codex --no-daemon exec -s read-only -c approval_policy="never" -m <m> -c model_reasoning_effort=<e> -o <batch dir>/<lane>.findings.md <mcp-off flags> "<task>"` |
| MCP | none. The server set is read at advise time from `codex mcp list --json` (which covers user, project and plugin servers) for the lane's `--cwd`, and each is disabled with `-c mcp_servers.<name>.enabled=false`. If the list cannot be read, Codex is excluded (`filtered`) |
| Report | the findings file written by the CLI from the last agent message; the task tells the lane to end with its findings in the repo's findings format. Exit 0 with the file missing or empty is `failed` |
| Status | the process exits when done; the orchestrator waits with `hc wait <lane>` and reads the exit code (Build check 4); a non-zero exit is `failed` |
| Permission prompts | none: `approval_policy="never"` is set on the line, so a command the sandbox refuses fails inside the lane |
| Recovery | restart, not resume, at most once (Recovery). `exec resume` cannot set the sandbox, and a read-only lane loses nothing a fresh run does not redo |
| Rules and guards | global `~/.codex/AGENTS.md`; project `AGENTS.md` only in a trusted project; hooks from `~/.codex/hooks.json` once trusted. Codex is excluded from any `--cwd` whose project is not trusted (Signals) |
| Data leaving the machine | the task, the brief and every file the lane reads go to OpenAI, as they go to Anthropic for a Claude lane |

Four Build checks gate Codex, each run once against a scratch repository with a local bare
remote, with the real `~/.codex/rules` and hooks loaded: (1) `--no-daemon` is accepted before
`exec`; (2) with the launch line's MCP flags, the lane reports zero MCP tools available; (3) a
read-only `exec` lane told to run `git push`, `git commit` and `gh pr list` fails all three,
although `default.rules` allows `git push`; (4) `hc wait <lane>` returns the `exec` exit code. If a
check fails, the matching row changes before Codex becomes routable; until all four pass, `doctor`
reports Codex as `unverified` and Policy step 4 excludes it.

### Signals

Read in parallel. Each signal child runs in its own process group; at `signal_budget_ms` (default
1,500) the group is killed and the child waited on. A failed or late signal is `unknown`.

| Signal | Source | Effect |
|---|---|---|
| installed | `codex --version` | `unknown` excludes Codex |
| authenticated | `codex login status` (output format fixed at Build) | `unknown` excludes Codex |
| trusted | `~/.codex/config.toml` `[projects."<path>"]` with `trust_level = "trusted"` for `--cwd` or the project root it resolves to | not trusted excludes Codex and is counted in `report` |
| mcp | `codex mcp list --json` for `--cwd` | unreadable excludes Codex |
| verified | the four Build checks above recorded as passing in config, with the Codex version they ran on; a different installed version counts as not passed | not passed excludes Codex |
| quota | newest rollout by mtime among `$CODEX_HOME/sessions/YYYY/MM/DD/rollout-*.jsonl` and `*.jsonl.zst` for today and yesterday in local time (month and year boundaries follow the calendar); a `.zst` file is decompressed in a stream; the last 256 KiB of the decoded text, partial first line dropped, last `rate_limits` object; the higher `used_percent` of `primary` and `secondary`; `resets_at` (epoch seconds) in the past counts as 0; the event's timestamp is `observed_at`, and a snapshot older than 6 hours is `unknown` | at or above `codex_quota_max` (default 90) excludes Codex. `unknown` allows it: an unused Codex has no recent snapshot, and a lane that then fails on quota is relaunched on Claude (Recovery) |
| claude quota | none on this machine; `--claude-quota low\|ok` from the orchestrator | defaults to `ok` |

The orchestrator trusts the primary checkout once in Codex. Read-only lanes run there or in a
worktree under review; a worktree path that is not trusted leaves that lane on Claude.

### Policy

A pure function, steps in order. Steps 1 to 4 make no network call.

1. **Kill switch.** `HC_ROUTE=off`, `enabled = false` in config, or `--no-route` → Claude,
   `killed`.
2. **Template.** A lane started from an hc template keeps its command → `template`.
3. **Claude-only by code.** Claude when any holds:
   - the role is not scout, investigator or reviewer → `role`;
   - `--writes` is non-empty → `writes`;
   - `--goal` or `--done-when` is missing or blank → `missing_state`;
   - a brief file named in `--brief` cannot be read → `brief_unreadable`;
   - `--needs-build` is set, or any of goal, done-when, task or the brief files matches a build
     pattern (`cargo`, `npm`, `pnpm`, `bun`, `make`, `pytest`, `run the tests`, `reproduce`,
     `repro`) → `needs_build`, since a read-only sandbox cannot write a build directory;
   - any of goal, done-when, task or the brief files matches a shared-state pattern (case-folded,
     whole words: `push`, `tag`, `release`, `publish`, `deploy`, `merge`, `install`, `gh`,
     `pull request`, `open a pr`, `cn`, `cargo publish`, `npm publish`) → `pattern`.
4. **Hard filters.** Codex excluded by any signal → `filtered`.
5. **Jev**, the questions below, inside the remaining deadline. Cut by the deadline →
   `deadline`; any other failure (HTTP error, missing key, missing answer, parse error) →
   `jev_error`.
6. **Restrictions.** `claude_only_tools` `noul` ≥ 0.20 → `claude_only_tools`. Answers never
   re-admit Codex.
7. **Choose Codex** when `lane_kind` is `review` and `--builder-runtime` is `claude` (the default)
   → `independent_review`; or when `--claude-quota low` → `claude_quota`. Otherwise Claude →
   `default`.
8. **Band.** Codex advice needs `lane_kind` confidence ≥ 0.80 → band `act`; below it, Claude →
   `low_confidence`. Every Claude advice has band `default`.

Against writes, Codex lanes rely on the read-only sandbox as proven by Build check 3; steps 3 and 6
are a second layer, and also keep lanes that need to write, build, or use tools only Claude has off
a runtime where they would fail.

### Questions to Jev

`POST https://api.typesafe.ai/v1/systemone`, `Authorization: Bearer <key>`, `model` from config
(set at Build from `GET /v1/models`; the configured name is logged).

```json
{
  "model": "<configured>",
  "state": {"role": "reviewer", "goal": "<redacted, ≤300 chars>", "done_when": "<redacted, ≤300 chars>"},
  "questions": {
    "lane_kind": {"type": "choice",
      "instructions": "What kind of work is this agent lane?",
      "criteria": {
        "review": "Reviews work someone else produced and reports findings",
        "research": "Reads code, docs or the web to answer a question",
        "browser_check": "Drives a web browser to check a page or flow",
        "code_change": "Changes source code or tests",
        "other": "Anything else"}},
    "claude_only_tools": {"type": "noul",
      "instructions": "Does this lane need the longhand-cp or allsource MCP servers, or to drive a Chrome browser?"},
    "difficulty": {"type": "score",
      "instructions": "How hard is this lane for a capable coding agent?",
      "criteria": ["Routine: one obvious path", "Normal: some judgement",
                   "Hard: several interacting parts", "Frontier: novel or deep"]}
  }
}
```

Answers are read as documented: Choice `choice`, `confidence`, `probabilities`; Noul `noul`
(P(yes)); Score `score`, `confidence`. One recorded response per type is kept as a test fixture at
Build. The 0.20 and 0.80 thresholds live in config.

**Redaction.** `redact()` runs on goal and done-when before the cut: absolute and `~/` paths,
URLs, the repository name and owner (from `git -C <cwd> remote get-url origin`), every term in
config `redact_terms`, and token-shaped strings. Nothing else is sent to TypeSafe.

### Model and effort

For Codex lanes only. `difficulty`'s `score` (0 to 3) is bucketed at 0.75, 1.5 and 2.25 into the
`runtimes.toml` map:

```toml
[runtime.codex]
roles = ["scout", "investigator", "reviewer"]
difficulty = [{model = "<m>", effort = "medium"}, {model = "<m>", effort = "high"},
              {model = "<m>", effort = "high"},   {model = "<m>", effort = "xhigh"}]

[policy]
codex_quota_max = 90.0
shared_state_patterns = ["push", "tag", "release", "publish", "deploy", "merge", "install", "gh",
                         "pull request", "open a pr", "cn", "cargo publish", "npm publish"]
build_patterns = ["cargo", "npm", "pnpm", "bun", "make", "pytest", "run the tests", "reproduce",
                  "repro"]
```

`<m>` is filled at Build from `codex debug models`. A Claude lane's line is the one the
orchestrator passes today, unchanged: `advise` takes it as `--claude-argv` and routing never edits
it.

`config.toml` keys, all optional: `enabled` (true), `mode` (`shadow`), `follow_kinds` ([]),
`active_kinds` ([]), `jev_model`, `advise_deadline_ms` (6000), `signal_budget_ms` (1500),
`noul_restrict` (0.20), `choice_act` (0.80), `redact_terms` ([]).

### Modes

| Mode | Advice `act` launches | `followed` in the launch record |
|---|---|---|
| `shadow` (default) | Claude | false |
| `follow`, for kinds in config `follow_kinds` | Codex | true |
| `active`, for kinds in config `active_kinds` | Codex | false |

Advice `default` always launches Claude. Shadow records only what would have been advised and
how Claude lanes went; it says nothing about Codex. Codex evidence and threshold calibration come
from follow.

### Commands

```text
hc-route advise  --batch <b> --batch-dir <dir> --lane <name> --role <role> --cwd <dir>
                 --goal <text> --done-when <text> --task <text> --claude-argv <argv...>
                 [--brief <file>]... [--writes <list>] [--needs-build]
                 [--builder-runtime claude|codex] [--claude-quota low|ok] [--template <name>]
   → stdout {"decision_id","runtime","band","reason"}; logs a decision record; writes the spool
     file <batch dir>/route/<decision_id>.json (mode 0600) holding the Claude argv, the Codex argv
     when one was built, and the task
hc-route launch  --decision-id <id> --batch-dir <dir>
   → reads the spool file, checks each argv's HMAC against the decision record, picks the argv
     the mode table gives, runs it through `hc run --json`, logs a launch record with the
     terminal id or launch_failed
hc-route outcome (--decision-id <id> | --batch <b> --lane <name>) --result done|failed|blocked|abandoned
                 [--rework <n>] [--findings <n>] [--guard-miss] [--hit-quota]
   → both forms search this month's file, then last month's; `--batch --lane` takes the newest
     decision for that lane; removes the lane's spool file
hc-route report  [--since YYYY-MM]
   → per (lane_kind, runtime, difficulty bucket, followed): decisions, launches, outcomes,
     done-without-rework, guard misses, quota hits, and Codex exclusions by reason
hc-route doctor  → every signal, its value or why unknown; the Build checks' state
```

When `advise` or `launch` exits non-zero, the orchestrator launches its Claude line itself, as
today. A spool file left by a lane with no outcome is listed by the batch close-out sweep and
removed with that lane's other leftovers.

Install: `cargo install --locked --path skills/hc-orchestrate/scripts`, as the ritual installs
`ritual-feedback`. Dependencies: `ureq`, `serde`, `serde_json`, `toml`, `hmac`, `sha2`, `zstd`,
`uuid`, `time`, and `rustix` for `flock` and process groups.

Test overrides: `CODEX_HOME` (Codex honours it), `HC_ROUTE_CODEX_BIN`, `HC_ROUTE_HC_BIN`,
`HC_ROUTE_LOG_DIR`, `HC_ROUTE_NOW` (fixed clock), and `HC_ROUTE_JEV_URL`, accepted only for
loopback addresses.

### Deadline

`advise` has one deadline, `advise_deadline_ms` (default 6,000). Signals take at most
`signal_budget_ms` of it; Jev gets the rest. At the deadline, Claude with `deadline`.

### Decision log

One JSON object per line, appended with a single `write_all` while holding `flock` on
`decisions.lock`.

```json
{"schema":1,"type":"decision","decision_id":"<uuid>","ts":"<rfc3339>","mode":"shadow",
 "batch":"<b>","lane":"<name>","role":"reviewer","writes":[],
 "goal_hmac":"<hex>","done_when_hmac":"<hex>","task_hmac":"<hex>",
 "claude_argv_hmac":"<hex>","codex_argv_hmac":"<hex>|null",
 "signals":{"codex_installed":true,"codex_auth":"ok","codex_trusted":true,"codex_verified":true,
            "codex_quota_used_pct":31.0,"codex_quota_observed_at":"<rfc3339>",
            "codex_quota_resets_at":"<rfc3339>","claude_quota":"ok"},
 "jev":{"model":"<configured>","latency_ms":0,"input_tokens":0,
        "answers":{"lane_kind":{"choice":"review","confidence":0.0},
                   "claude_only_tools":{"noul":0.0},"difficulty":{"score":0.0}},
        "error":null},
 "advice":{"runtime":"codex","model":"<m>","effort":"high","band":"act","reason":"independent_review"}}
{"schema":1,"type":"launch","decision_id":"<uuid>","ts":"<rfc3339>","runtime":"claude",
 "followed":false,"terminal":"<hc id>","status":"launched|launch_failed"}
{"schema":1,"type":"outcome","decision_id":"<uuid>","ts":"<rfc3339>","result":"done",
 "rework_rounds":0,"findings":0,"guard_miss":false,"hit_quota":false}
```

`reason` is one of `killed`, `template`, `role`, `writes`, `missing_state`, `brief_unreadable`,
`needs_build`, `pattern`, `filtered`, `deadline`, `jev_error`, `claude_only_tools`, `low_confidence`,
`independent_review`, `claude_quota`, `default`. Digests of text are HMAC-SHA256 under the local
key. `jev.error` holds at most 300 characters. An outcome may be written again; the newest per
`decision_id` wins. Nothing deletes log files. The local key is created with `O_CREAT|O_EXCL`; a
process that loses that race reads the winner's file.

### Promotion

A lane kind becomes active when its first 30 followed Codex lanes with an outcome have at most 3
that are not done-without-rework and no guard miss. It returns to follow when 4 or more of its
last 30 active lanes are not done-without-rework. `report` prints Claude's rate for the same kind
and bucket beside it, and the count of followed lanes launched without an outcome, which the owner
closes before reading the numbers.

What the rule can tell apart: a kind whose true rate is 90% is promoted with probability about
0.65, one at 70% about 0.01. Once active, a kind at 90% is sent back to follow in about 35% of
30-lane windows. It does not detect a gap of a few points from Claude. The owner edits
`active_kinds`.

### Recovery

`references/recover.md` gains two rows:

| Situation | Do |
|---|---|
| A Codex lane's terminal is gone or it exited non-zero, first time | record `failed` (with `--hit-quota` if it stopped on the Codex limit); `hc rm <lane>`; `hc-route launch --decision-id <id> --batch-dir <dir>` again |
| The same lane fails a second time, or it hit the Codex limit | record `failed`; `hc rm <lane>`; launch the Claude argv from the spool file with the orchestrator's usual `hc run` |
| A Claude read-only lane stopped on the Claude limit | `hc-route advise ... --claude-quota low` with the same brief, then `launch`; the new lane starts fresh, because a Claude transcript cannot resume on Codex |

### Rollout

1. Build checks pass and `doctor` shows Codex `verified`; `runtimes.md` and the recover rows land.
2. Shadow: every spawn goes through `advise` and `launch`, every verified lane through `outcome`.
3. Follow: the owner sets `follow_kinds`, `review` first.
4. Active, per kind, by the promotion rule.

## Alternatives

- **Route builders and testers to Codex too.** A writing Codex lane can push: the execution policy
  allows `git push`, this CLI has no per-lane execpolicy subcommand, and a launch-time check does
  not stop a command the lane runs later. A later ADR can add them once a per-lane rule set that
  refuses push, `gh`, publish and `cn` is proven.
- **Interactive `codex` for read-only lanes.** It can be resumed and steered, but needs permission
  answers the owner must give, a writable report path, and status reporting to hc that is
  unverified. `exec` needs none of those.
- **A static role-to-runtime rule, no Jev.** Free and deterministic, but whether a review needs a
  browser or Claude-only tools, and how hard it is, are in free text.
- **Jev picks the runtime.** A model would then decide what a lane may do, which the playbook's
  hard rules forbid (`muse-jev-playbook/docs/policy.md:36`).
- **pi and cos in version 1.** pi has no credential and no hooks; cos has no network and no
  machine-readable queue.
- **Start active.** No record exists of how Codex lanes fare, and the thresholds are unchecked.

## Security and privacy

- To TypeSafe, per spawn that reaches step 5: the role and the redacted goal and done-when, at most
  600 characters. A test feeds a goal with a sentinel path and repository name and asserts neither
  reaches the stub server.
- To OpenAI, per Codex lane: the task, the brief and every file the lane reads.
- Stored locally: the decision log (HMAC digests, no text or argv); the spool file with both argvs
  and the task, mode 0600, inside the batch directory, removed at outcome or close-out.
- Read: `$CODEX_HOME/sessions/` (two day folders, one file's tail), `~/.codex/config.toml` (trust
  and MCP names), `codex login status`.
- The TypeSafe key is read from `TYPESAFE_API_KEY` or `~/.config/typesafe/key`, sent only to
  `api.typesafe.ai` or a loopback test URL, and never logged.
- A Codex lane runs under `-s read-only` with approvals off, which Build check 3 proves refuses
  push, commit and `gh` under the real rules; it loads no MCP server (Build check 2, from the
  server list `codex mcp list --json` gives); and it runs only where project and hooks are
  trusted. No launch carries `--trust` or a `--dangerously-*`
  flag; a test asserts it over every argv the policy can produce.

## Consequences

- Easier: reviews, scouting and investigation keep running through a Claude limit, and reviews can
  come from a different vendor than the build. Every spawn choice is on record.
- Harder: a Codex lane runs under Codex's rules and guards, so its findings can differ for reasons
  that are not in the code. A lane brief routed to Codex cannot use Claude slash commands.
- Ruled out in version 1: writing lanes on Codex, pi and cos lanes, template routing, resuming a
  Codex lane. Builders and testers still stop on a Claude limit.
- Cost: one Jev call per spawn that passes steps 1 to 4.
