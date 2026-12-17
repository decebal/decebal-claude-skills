# ritual, zero to hero

From a fresh machine to a shipped change, run as one flow. Two skills in this repo do it:
[`ritual`](../skills/ritual/SKILL.md) (lean) and [`ritual-full`](../skills/ritual-full/SKILL.md)
(every tool on). This guide installs everything, then walks one toy feature through both. To see a
real flow, measured step by step, open [ritual-explained.html](ritual-explained.html) (source:
[ritual-explained.md](ritual-explained.md), raw evidence in [ritual-proof/](ritual-proof/)).

Commands here were checked on macOS against `cn` (Chronis 0.9.3) and `cos` 0.3.0. Linux steps
follow each tool's own install docs and were not run on Linux for this guide.

## 1. What ritual is

Planned work goes through seven steps. Each step writes a file and names it on a **Chronis epic**,
the flow's anchor, so any session (or `cos flows`) can read where the flow is from the epic alone.
Gates sit between steps, and exactly one of them waits on a person: approving the design.

```mermaid
flowchart LR
    T[Think<br/>brief] --> S[Spec<br/>design + review]
    S --> G1{{"approved and unchanged?<br/>ritual-feedback check"}}
    G1 -- yes --> P[Plan<br/>plan + beads]
    G1 -- no --> S
    P --> B[Build<br/>commits per bead]
    B --> G2{{"every bead done,<br/>tests ran?"}}
    G2 -- yes --> R[Review<br/>fresh context]
    G2 -- no --> B
    R --> G3{{"clean review newer<br/>than last change?"}}
    G3 -- yes --> SH[Ship<br/>one PR, one commit]
    G3 -- findings --> B
    SH --> RF[Reflect<br/>report, drift]
    H((person)) -. approves in Chronis .-> G1
```

- **One flow, one epic.** The epic's description carries `ritual-<key>: <value>` lines; the newest
  line of each key wins.
- **One ADR, the rest in Chronis.** The approved design is the flow's one ADR under `docs/adr/`;
  the feature also edits the product docs it changes. Brief, design reviews, plan, code review and
  report are appended to the epic's flow record, a closed Chronis task, and never committed.
- **Gates.** Spec to Plan needs an approved, unchanged design. Build to Review needs every bead
  done and tests run. Review to Ship needs a clean fresh-context review newer than the last change.
- **One human approval.** A person approves the design. Nothing else in the flow waits on a
  person.

## 2. Two flavours

| | `ritual` | `ritual-full` |
|---|---|---|
| Required | `cn`, `ritual-feedback` | `cn`, `ritual-feedback`, allstack, semantic-isa, graphify, claude-guard, the `pr-proof` skill and the `forge` plugin's `forge-prove-it`; `cos` is a soft row |
| Missing tool | that path is skipped | the agent installs it and checks again; it stops only when an install fails, with the command and error |
| Tier | always the lean flow | picks the cheapest tier first: `none` (no flow), `lean` (runs `ritual`) or `full`, by the change's facts and TypeSafe Jev |
| In-flow questions | asked in conversation | sent to `ritual-feedback decide` (TypeSafe Jev) first; you are asked only below 0.50 confidence, at approval, after a third review round, and before an irreversible external action |
| Design | decision, context, design, alternatives, security, testing, confidence, acceptance | the same plus a mandatory **Semantic ISA** section |
| Design review | two fresh-context reviewer agents | the same two, checking the ISA section too |
| Build and Review | in session or hired; the repo's prove-it on every Review | hired `builder` and `reviewer` per bead; prove-it plus the sink-to-VERIFY check |
| EGM | off; opt-in when you ask for it | off; opt-in when you ask for it |

Pick `ritual` for small repos or a first run. Pick `ritual-full` when the change has side effects
worth naming (files, network, APIs, messages, deploys, data writes).

## 3. Install from zero

One command per line. Each block ends with a check and the output it should show.

### 3.1 Rust toolchain

From [rustup.rs](https://rustup.rs):

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
cargo --version
```

Expect `cargo 1.x.y (…)`.

### 3.2 Claude Code and gh

Install Claude Code per its [setup docs](https://code.claude.com/docs/en/setup) and the GitHub CLI
per [cli.github.com](https://cli.github.com), then log in to both:

```sh
claude --version
gh auth status
```

Expect a version string and `Logged in to github.com`.

### 3.3 Chronis (`cn`), required

[crates.io/crates/chronis](https://crates.io/crates/chronis): "Event-sourced task CLI powered by
the AllSource embedded database".

```sh
cargo install chronis
cn --help
```

Expect `Chronis — the agent-native task CLI. Event-sourced, TOON-optimized.` and a command list
including `init`, `task`, `ready`, `claim`, `done`, `approve`, `dep`, `migrate-beads`. `cn` has no
`--version` flag. Then, once per repo, in its main checkout:

```sh
cn init --toon
```

Expect `Initialized chronis workspace in <repo>/.chronis`.

### 3.4 This repo's skills

```sh
git clone https://github.com/decebal/decebal-claude-skills ~/src/decebal-claude-skills
```

Copy the skills the flow uses (run from the clone):

```sh
cp -R skills/ritual ~/.claude/skills/ritual
cp -R skills/ritual-full ~/.claude/skills/ritual-full
cp -R skills/semantic-isa ~/.claude/skills/semantic-isa
cp -R skills/pr-proof ~/.claude/skills/pr-proof
ls ~/.claude/skills
```

Expect the four names in the listing. `forge-prove-it` writes a skill into the repo it runs in,
so it ships as the `forge` plugin and is never copied under `skills/`. In Claude Code:

```text
/plugin marketplace add decebal/decebal-claude-skills
/plugin install forge@decebal-claude-skills
```
 Think runs in conversation, so `brainstorming` is not
needed. semantic-isa's DESIGN mode also borrows `arch`,
`security-review`, `rust-clean-architecture` and `integration-test`; copy them the same way if you
want those steps. To link every skill at once instead, see [skillsync](skillsync.md)
(`skillsync skills install`).

### 3.5 allstack, required by ritual-full

From [all-source-os/allstack](https://github.com/all-source-os/allstack):

```sh
git clone https://github.com/all-source-os/allstack ~/src/allstack
```

Then, in the clone:

```sh
cargo install --path . --locked
allstack doctor
```

Expect JSON with `"executables_ready": true`. `setup_ready: false` is fine: the ritual uses
only run-free tools (`doctor`, `recall`, `catalog`, `check`, `remember`) and never runs
`allstack init`. `allstack check` refuses until `.allstack/` is git-ignored; the ritual appends it
to the repo's local `info/exclude`.

EGM is opt-in and not part of this install: add it per the
[EGM README](https://github.com/google/elephant-goldfish-model#install) only if you will ask for
it, and the ritual checks `claude plugin list` before using it.

### 3.6 cos (chief of staff)

From the [chief-of-staff-v3 README](https://github.com/decebal/chief-of-staff-v3#install). Optional: the
ritual's hires and `cos flows` use it; approval and its check do not. Needs
Claude Code logged in, `gh`, Rust and [Task](https://taskfile.dev/installation/)
(`brew install go-task` on macOS).

```sh
git clone https://github.com/decebal/chief-of-staff-v3 ~/src/chief-of-staff-v3
```

Then, in the clone (`task setup` seeds `context/` and `.chief-of-staff/`, builds, and installs
`cos` into `~/.cargo/bin` and its agents into `~/.claude/agents`):

```sh
task setup
cos --version
cos ritual --help
```

Expect the subcommand `check`; `cos` writes no approval. `cos flows` needs the
`tasks` source approved in the workspace profile (set up with the starter kit's
`START-HERE.md`) and scans `--projects <dir>` (env `COS_PROJECTS`) for repos with `.chronis/`.
The cos README lists scheduling and opening reports as macOS-only; the ritual commands are plain
Rust and were not tried on Linux.

### 3.7 claude-guard

From this repo ([hooks/README.md](../hooks/README.md)), run in the clone:

```sh
cargo install --path gates/rust/claude-guard
cargo install --path gates/rust/skillsync
skillsync hooks install --dry-run
skillsync hooks install
```

Check that the hooks are registered (claude-guard does not gate approval: an agent may run
`cn approve` when you tell it to):

```sh
command -v claude-guard
grep -cE 'claude-guard (infra-guard|bash-hygiene)' ~/.claude/settings.json
```

Expect the binary's path and a count of `2` or more. (`claude-guard` has no `--help`: with no
subcommand it prints its usage and exits 2.)

### 3.8 graphify

From the [graphify README](https://github.com/Graphify-Labs/graphify) (needs Python 3.10+ and
[uv](https://docs.astral.sh/uv/)):

```sh
uv tool install graphifyy
graphify install
graphify --help
```

If `graphify --help` exits 126 with `bad interpreter`, the binary points at a removed pipx venv:
run `uv tool install graphifyy` again.

A repo's graph lives in `graphify-out/`, built with the graphify skill. Optional in `ritual`; in
`ritual-full` the agent builds it when it is missing.

## 4. First flow, lean (`ritual`)

The toy: a `hello` CLI repo. The feature: `hello --share` posts the greeting to a webhook URL
from the config file and appends it to a local history file.

Ask Claude: "plan this feature: hello --share posts the greeting to the configured webhook".
The skill reports the step in one line (`ritual: hello <epic> is at think because no epic yet`)
and works through the steps below. The commands are what it runs; you only answer its questions,
the approval among them.

**Think.** It asks one question per message, then creates the epic and its flow record in the
main checkout, the brief on the record. No file is written:

```sh
cn task create "Share flag" --type epic --toon --description "Post the greeting to the configured webhook."
cn task create "Share flag: flow record" --toon --description $'Flow record of t-561aed.\n\n## Think: brief\n…'
cn done t-7b20c4 --toon --reason "Flow record of t-561aed; appended to until Reflect"
cn task edit t-561aed --toon --append-description $'ritual-record: t-7b20c4\nritual-brief: record'
```

Output: `created:epic:t-561aed:Share flag`, `created:task:t-7b20c4:Share flag: flow record` (ids
are random).

**Spec.** It cuts the flow's branch in its own worktree, names it, drafts the design as the flow's
ADR (`docs/adr/0007-share-flag.md`, the next free number), appends testing, confidence and
acceptance to the record, has two fresh-context reviewers write their reviews to the untracked
`$(git rev-parse --path-format=absolute --git-common-dir)/ritual/t-561aed/`, each with
`verdict: clean`, appends both to
the record, and names the ADR:

```sh
git worktree add -b feat/share-flag ../hello-share-flag origin/main
cn task edit t-561aed --append-description "ritual-branch: feat/share-flag" --toon
cn task edit t-561aed --append-description "ritual-design: docs/adr/0007-share-flag.md" --toon
```

Each edit prints `ok:edited:t-561aed`. Then it names the ADR, its digest and both verdicts,
and asks whether to approve. Approval is your decision; you answer in the conversation, for
example "approve the share-flag design", and Claude runs the commands from the main checkout:

```sh
ritual-feedback digest t-561aed      # docs/adr/0007-share-flag.md sha256:<hex>
cn task edit t-561aed --append-description "ritual-approved: docs/adr/0007-share-flag.md sha256:<hex> by Your Name" --toon
cn approve t-561aed --toon
ritual-feedback check t-561aed       # approved: ... exit 0
```

The digest is read from the newer of `feat/share-flag` and `origin/feat/share-flag`, the same
bytes the check reads, and Claude quotes your instruction in its report.

**Plan.** The gate first; before approval it prints `unapproved` and exits 1:

```sh
ritual-feedback check t-561aed
```

Exit 0, then it appends the plan to the record (`ritual-plan: record`), with one story for the
README's usage section, and cuts beads as a graph:

```sh
cn task create "US-001: read webhook URL from config" --parent t-561aed --priority p1 --toon --description "As a user ..."
cn task create "US-002: post greeting on --share" --parent t-561aed --priority p1 --blocked-by <US-001 id> --toon --description "As a user ..."
cn ready --toon
```

Only US-001 is ready; US-002 shows `blocked_by` US-001.

**Build.** Per ready bead: `cn claim <id> --toon`, test first, code, test green, commit on
`feat/share-flag`, then `cn done <id> --toon --reason "<commit, test command, result>"`.

**Review.** `hello` has no `.claude/skills/prove-it/SKILL.md`, so Claude runs
`/forge:forge-prove-it --host claude --dry-run`, then `/forge:forge-prove-it --host claude --no-interview`,
and keeps the `UNVERIFIED:` lines for the PR body. A fresh-context reviewer reads the ADR, the
diff and the repo, runs the feature (each command as an `allstack check` receipt), runs the new
prove-it on the PR range, and appends its review to the record:
`ritual-review: record clean`.

**Ship.** One commit (the ADR, the code, the README edit and the forged prove-it), `pr-proof`
evidence, one PR whose body lists the open questions: `ritual-pr: <url>`. After the merge:
`ritual-shipped: <merge commit>`.

**Reflect.** The report appended to the record, `ritual-report: record`, then
`cn done t-561aed --toon --reason "Shipped in <PR>; ADR docs/adr/0007-share-flag.md"`. No PR,
unless the ADR or the README drifted from the code.

At the end `cn show t-561aed --toon` reads like this (the description is one line with `\n`
escapes; wrapped here):

```text
id:t-561aed
type:epic
title:Share flag
description:Post the greeting to the configured webhook.\nritual-record: t-7b20c4\nritual-brief: record
  \nritual-branch: feat/share-flag\nritual-design: docs/adr/0007-share-flag.md
  \nritual-approved: docs/adr/0007-share-flag.md sha256:<hex> by Your Name
  \nritual-plan: record\nritual-review: record clean
  \nritual-pr: https://github.com/<you>/hello/pull/1\nritual-shipped: <merge commit>
  \nritual-report: record
priority:p2
status:done
---
[id|status|title]
<id>|done|US-001: read webhook URL from config
<id>|done|US-002: post greeting on --share
[timestamp|event_type]
…|task.created
…|task.updated
```

`cn show t-7b20c4 --toon` holds the flow's history: `## Think: brief`, `## Spec: testing,
confidence, acceptance`, each `## Spec: design review`, `## Plan`, `## Review` and
`## Reflect: what shipped`, in order.

The bead table and the gate printing `unapproved` (then from `cos ritual check`) were observed in a scratch repo when
each step still wrote a file; the descriptions above follow the current layout and were not re-run.

## 5. Same flow, `ritual-full`

Ask: "ritual full: hello --share posts the greeting to the configured webhook". Differences:

1. **Tier.** The change adds a webhook POST, a new side effect, so it runs `full` without a
   TypeSafe call.
2. **Preflight** is `ritual-feedback preflight --full`. It prints one line, for example
   `preflight: cn ok · allstack ok · semantic-isa ok · graphify missing (not on PATH: uv tool install graphifyy then graphify install) · claude-guard ok · skills ok · feedback ok · cos ok · 3 cached, 0 checked`,
   and exits 1. The agent runs the printed install itself, reruns with `--stale graphify`, and
   stops only if the install fails. A missing row is rechecked on every run. Spawning checks that pass are cached in `~/.ritual/preflight.json` per binary path, size and
   mtime, so later flows spawn nothing until a binary changes; `--recheck` redoes them and
   `--stale <tool>` redoes one after it fails in use.
3. **Think.** In conversation, with `allstack recall "share webhook"` for earlier decisions and
   `graphify query` on the config and HTTP modules. Clarifying questions go to
   `ritual-feedback decide` first; you are asked only when its confidence is below 0.50.
4. **Spec.** Claude drafts the design with the Semantic ISA section (below). Two reviewer agents
   in separate fresh contexts, each given only `docs/adr/0007-share-flag.md`, the record's
   `## Spec:` section text and
   the repo root; one may be a hired Goldfish
   (`cos agents spawn --role ritual-goldfish --repo ../hello-share-flag --prompt "Review docs/adr/0007-share-flag.md"`;
   not run for this guide). Findings are resolved in the ADR and both reviews re-run, at most
   three rounds, until clean on the same digest; then your approval and `ritual-feedback check`, as in
   section 4.
5. **Plan.** Each sink gets a bead whose done-when is its VERIFY test.
6. **Build and Review.** `cos agents spawn --role builder` per ready bead; the reviewer runs the
   repo's prove-it (forged as in section 4) and confirms each sink's VERIFY in code.
7. **Reflect.** Claude compares the design with the code by hand; any new sink goes in the report
   and the design.

Say "use EGM" to swap Think, Spec or Reflect for EGM's commands
([opt-in table](../skills/ritual/SKILL.md#opt-in-egm)).

The ISA section for the toy:

```markdown
## Semantic ISA

### Side-effect inventory
| Capability | System | Reversible? | Affected if it misfires |
|---|---|---|---|
| append to ~/.hello/history | local file | yes (edit file) | the user |
| POST greeting to webhook | network | no | whoever reads the webhook's channel |

### Instructions
| Instruction | Core | Governance property | Sink? |
|---|---|---|---|
| `LOAD(config.webhook_url)` | Memory | Deterministic I/O | no |
| `STORE(history.append)` | Memory | Deterministic I/O | no |
| `VERIFY(webhook_allowed)` | Normative | Deterministic checkpoint | no |
| `VERIFY(name_shape)` | Normative | Deterministic checkpoint | no |
| `TOOL_CALL(webhook.post)` | Execution | Terminal action | **yes** |

Binding for the sink: `{ url: string (https), text: string (max 200) }`, `additionalProperties: false`.

### Taint and sinks
Sources: `--name` (user input), the config file (user-editable). Sink: `TOOL_CALL(webhook.post)`.

| Sink | Cleared by | Check |
|---|---|---|
| `TOOL_CALL(webhook.post)` | `VERIFY(webhook_allowed)` + `VERIFY(name_shape)` | URL scheme is https and host is in `share.allowed_hosts`; name matches `^[A-Za-z .'-]{1,40}$` |

### Violations
| Violation | Evidence | Recovery |
|---|---|---|
| host not allowed | host, config path | exit 2, print the allowed hosts; nothing sent |
| name fails shape | the rejected name | exit 2; history not written |

### ISA test matrix
| Case | Expectation |
|---|---|
| allowed host, valid name | one POST, one history line |
| http URL or unlisted host | refused, no POST |
| name with control characters | refused, no POST, no history line |
```

A change with no side effects writes one line instead, with the evidence: `No side effects: the
diff touches only src/format.rs (pure string formatting).`

## 6. Gates and the human approval

| Gate | Blocks | Checked by |
|---|---|---|
| Spec → Plan | cutting beads | `ritual-feedback check <epic>` exits 0: approved, and the design's sha256 equals the newest `ritual-approved:` digest |
| Build → Review | review | every bead done; the tests ran (a compile, lint or `--no-run` build is not a test run) |
| Review → Ship | the PR | a fresh-context review that ran the repo's prove-it, newer than the last change, says `clean` |
| Ship | merge | one PR, one commit, test plan ticked |

The approval is what makes the design a decision rather than the author's opinion of its own
work, so it is the user's. The model:

- an agent appends the `ritual-approved:` line and runs `cn approve` only when the user
  explicitly tells it to approve in the conversation, and quotes that instruction in its report;
- the skills forbid approval on the agent's own initiative, including to unblock itself, and
  forbid inferring it from silence or a clean review;
- claude-guard does not deny either command. Nothing in the hook authenticates the instruction.

The limits: an explicit instruction in the conversation is the only check, and the name in the
line is typed, not an identity. A call hidden behind a variable, `eval` or a script is not
seen by any hook ([cos ritual docs](https://github.com/decebal/chief-of-staff-v3/blob/main/docs/ritual.md#what-approval-does-and-does-not-stop)).

## 7. The repo's own notes

Each repo has facts the flow must respect: version pins, ticket keys, release paths, CI-only
steps. They live in the repo, in its `CLAUDE.md` (or `AGENTS.md`) or a rule under
`.claude/rules/`, shaped as [repo-notes.md](../skills/ritual/references/repo-notes.md) describes,
and the skill reads them before Build and Ship. When one is missing, the agent finds it in the
repo and proposes adding it to `CLAUDE.md` in the flow's PR; nothing goes into the installed
skill. A fictional example, as a section of the repo's `CLAUDE.md`:

```markdown
## Acme repo notes

| | |
|---|---|
| Runtime | Bun, pinned in `packageManager`; Rust pinned in `rust-toolchain.toml` |
| Monorepo | Turborepo; `bun run ci` at the root |
| Tests and lint | `bun test` locally; e2e only in CI (`e2e.yml`) |
| Ticket key | `ACME-123` in the branch (`feat/ACME-123-share-flag`) and the PR title (`feat(ACME-123): …`) |
| Tracker | `.chronis/`; old `.beads/` in `acme-api`, migrate first |
| Release path | tags build in CI; signing runs only in CI with the release environment's secrets |
| Infra | Terraform in `infra/`; deploys authenticate through CI OIDC, never a laptop |
```

## 8. Troubleshooting

| Symptom | Cause | Fix |
|---|---|---|
| `cn show <epic>` says not found in a worktree; `cn list` is empty | each linked worktree has its own untracked `.chronis/` | run `cn` from the main checkout; check `git rev-parse --git-common-dir` and `--git-dir` print the same directory |
| `ritual-feedback check` prints `changed since approval` | the design's bytes changed after approval (drift) | back to Spec: new review on the new digest, new approval. Keep the plan in its own file so planning never edits the design |
| `ritual-feedback check` prints `missing design` | no `ritual-design:` line, or the file is not on the flow's branch | commit the design on the branch and append the line |
| `ritual-feedback check` prints `diverged` | the local flow branch and `origin/<branch>` each hold commits the other lacks | fast-forward or rebase one onto the other, then check again |
| agent reports `decide: unavailable (no TYPESAFE_API_KEY …)` | no TypeSafe key on the machine | put the key in `~/.config/typesafe/key`; until then the agent decides on its own judgment and says so |
| agent did not approve when asked | the instruction was not explicit in the conversation, or the design is not clean | say "approve <design>" in the conversation; the agent checks the review verdict and the digest before recording it |
| you asked for EGM and Claude says it is missing | `claude plugin list` shows no `egm@egm`, or the session started before install | install per the EGM README, start a new session; without it the native path runs |
| `allstack check` errors `ignore .allstack/ before retaining command evidence` | `.allstack/` is not git-ignored | append `.allstack/` to `info/exclude` under `git rev-parse --git-common-dir` |
| `allstack check` errors `check requires an absolute executable path` | argv starts with a bare name | pass the path `command -v <tool>` prints |
| ritual-full preflight stops on a tool | the agent's install of that row failed | the report names the command and its error; fix the cause (network, toolchain), then ask the agent to rerun |
| `cn task create` errors `unexpected argument '- '` | a description starting with `-` reads as a flag | `--description="- [ ] …"` or start the text with words |
| repo has `.beads/` and no `.chronis/` | legacy beads tracker | `cn migrate-beads --toon`, then verify with `cn list --toon` before Plan |
| `cos flows` shows nothing | `tasks` source not approved in the cos profile, or the repo is not directly under `--projects` | approve the source per `START-HERE.md`; pass `--projects <dir>` |

## 9. Glossary

| Term | Meaning |
|---|---|
| epic | the Chronis task of `--type epic` that anchors one flow and carries its `ritual-*` lines |
| bead | one story under the epic: a Chronis task an agent can finish in one session |
| ready set | open beads with nothing blocking them: `cn ready --toon` |
| Elephant | the author with the full context, who drafts the brief and design (EGM's term) |
| prove-it | the repo's own generated feature reviewer (`forge-prove-it` writes it); Review runs it on every PR |
| Goldfish | a reviewer with no memory of the author's conversation: only the document and the code |
| drift | the design no longer matches what was approved, or the code no longer matches the design |
| sink | an Execution instruction where tainted data must never arrive unchecked: an outbound message, a payment, a delete, a write to a shared system |
| taint | the mark on data from an untrusted source (user input, fetched content, model output) and anything computed from it |
| VERIFY | a deterministic, stated check that clears taint before a sink; "the model judged it safe" is not one |

Further reading: [ritual](../skills/ritual/SKILL.md), [ritual-full](../skills/ritual-full/SKILL.md),
[semantic-isa](../skills/semantic-isa/SKILL.md), [EGM getting started](https://github.com/google/elephant-goldfish-model/blob/main/docs/getting_started.md),
[cos ritual flows](https://github.com/decebal/chief-of-staff-v3/blob/main/docs/ritual.md).
