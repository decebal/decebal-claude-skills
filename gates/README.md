# Gates

The tooling the [rules](../rules/) reference, extracted from a production
Rust + TypeScript monorepo and de-identified.

Everything here exists because the rule alone was not enough. A rule tells the
next person what to do; a gate is what happens when they do not — and where no
CI check can be REQUIRED (a private repo on a free plan cannot have protected
branches or rulesets), the pre-push hook is not belt-and-braces, **it is the
braces**. See [rules/testing-gates.md](../rules/testing-gates.md).

## What is here

| Gate | Language | Does |
|---|---|---|
| [`sh/check-branch-not-merged.sh`](sh/check-branch-not-merged.sh) | bash | Refuses a push to a squash-merged (dead) branch. Fails OPEN with no `gh` |
| [`sh/hook-gate-lib.sh`](sh/hook-gate-lib.sh) | bash | `run_gate` — the 300s ceiling, the clamp, the bounded runner, the cold-cache probe and warm-up |
| [`sh/agent-worktree.sh`](sh/agent-worktree.sh) | bash | One isolated worktree per agent, seeded from [`worktree-seed.conf`](worktree-seed.conf) and verified on disk |
| [`rust/claude-guard`](rust/claude-guard) | Rust | The three guard-rail hooks, plus the trust helper — see [hooks/README.md](../hooks/README.md) |
| [`rust/staged-scope`](rust/staged-scope) | Rust | Which gates does this diff actually need? Default-deny: anything unmatched is `unknown` |
| [`rust/check-no-id-refs`](rust/check-no-id-refs) | Rust | No task-tracker ids in source comments — they mean nothing without the tracker |
| [`rust/check-test-hangs`](rust/check-test-hangs) | Rust | Rejects unbounded real blocking I/O in test files, at authoring time |
| [`rust/fmt-check`](rust/fmt-check) | Rust | Whole-repo `rustfmt --check` **without invoking cargo**, so it takes no build locks |
| [`rust/rust-effective-diff`](rust/rust-effective-diff) | Rust | Is this `.rs` change code-effective, or comments and whitespace? |
| [`rust/target-sweep`](rust/target-sweep) | Rust | Reclaim a build directory without forcing a cold rebuild |
| [`target-gc`](https://github.com/decebal/target-gc) (own crate) | Rust | Evict idle Cargo build directories machine-wide, only under disk pressure or past an age, never one in use. `cargo install target-gc`; ships a skill and plugin — see [docs/target-dir-cleanup.md](../docs/target-dir-cleanup.md) |
| [`rust/graph-audit`](rust/graph-audit) | Rust | Cross-check docs and tasks against a code-graph oracle |
| [`rust/skill-audit`](rust/skill-audit) | Rust | What the session-start listing of skills, agents and MCP instructions costs, and which entries any transcript ever used |
| [`rust/render-agent-docs`](rust/render-agent-docs) | Rust | One manifest → `CLAUDE.md` + `AGENTS.md`, with a `--check` drift gate |
| [`rust/docs-curation-check`](rust/docs-curation-check) | Rust | `docs/` holds current truth: only declared living folders, no dated names, a file ceiling, an index line cap, every relative link resolving; `Owns:` drift warned |
| [`rust/layer-boundary-check`](rust/layer-boundary-check) | Rust | The dependency direction, derived from a declared order. Ceilings that ratchet |
| [`rust/forbidden-pattern-check`](rust/forbidden-pattern-check) | Rust | Named patterns must not appear under named paths. `home` names the file a construct lives in, `except` its sanctioned line shape (`allow` is a deprecated alias for `home`); `--files` narrows a run to the changed files |
| [`rust/authority-check`](rust/authority-check) | Rust | One file owns a derived verdict; every other layer renders it |
| [`rust/test-script-check`](rust/test-script-check) | Rust | A package owning suites but declaring no runner runs in no gate anywhere |
| [`rust/vendor-attribution-check`](rust/vendor-attribution-check) | Rust | A vendored dependency ships its LICENSE, its `license` field and a NOTICE entry |
| [`rust/workspace-isolation-check`](rust/workspace-isolation-check) | Rust | One half of a repo must not enter the other's build graph |
| [`rust/contract-set-drift`](rust/contract-set-drift) | Rust | Two halves of a contract must declare the same SETS — a version cannot see this |
| [`rust/price-table-check`](rust/price-table-check) | Rust | A shipped price table against a published reference |
| [`rust/trophy-check`](rust/trophy-check) | Rust | Every test a plan promised must be a test the runner can enumerate |
| [`rust/dev-preflight`](rust/dev-preflight) | Rust | Reap the orphan that makes the next dev launch look like a hang |
| [`rust/ci-surface-check`](rust/ci-surface-check) | Rust | Every GitHub Actions trigger, job and step carries a reason in a manifest; an unlisted one and a stale entry both fail |
| [`rust/release-notes`](rust/release-notes) | Rust | Every `feat`/`fix` commit carries a `Release-note:` trailer; drafts and prints the release notes from them |
| [`rust/pending-button-check`](rust/pending-button-check) | Rust | A Svelte `<Button>` that relabels while busy must pass `loading`, not only `disabled` |
| [`rust/web-bundle-budget`](rust/web-bundle-budget) | Rust | Raw-byte budgets for built JavaScript and CSS: total, and the largest single asset |
| [`rust/build-output-secret-scan`](rust/build-output-secret-scan) | Rust | Fails a release job when a named secret's value landed in build output a CI cache would save |
| [`rust/pr-pipeline`](rust/pr-pipeline) | Rust | Buckets open PRs as ready, needs-review or blocked from merge-tree, commits per author and SHA-stamped review markers |
| [`rust/ci-usage`](rust/ci-usage) | Rust | Attributes GitHub Actions billed minutes to workflows and jobs, checked against the billing report |
| [`rust/comment-audit`](rust/comment-audit) | Rust | How much prose lives in Rust source; an autoresearch evaluator with floors that stop a loop deleting docs to win |
| [`rust/vendor-source`](rust/vendor-source) | Rust | Copies a pinned crate's source at an exact revision, with a per-file attribution header |
| [`ts/check-remote-recovery.ts`](ts/check-remote-recovery.ts) | TypeScript | A failure branch that offers the reader nothing fails the push |
| [`ts/remote-state.ts`](ts/remote-state.ts) | TypeScript | The `RemoteState<T>` type the gate above backs up — the primary mechanism |
| [`ts/setup-git-keepalive.ts`](ts/setup-git-keepalive.ts) | TypeScript | SSH keepalive so a long hook does not lose the push transport |
| [`rust/task-gates`](rust/task-gates) | Rust | Orchestrates and runs configured checks; manages services; posts status to GitHub. Checks run on the author's machine, never in CI |
| [`rust/owned-process`](rust/owned-process) | Rust (library) | A child with one owner for its whole life: a deadline that kills and reaps it, a process tree killed as one group, pid and group liveness probes. `task-gates` runs every check through it |

## Why some are shell, some Rust, one TypeScript

Default is Rust. The exceptions each have a reason:

- **`hook-gate-lib.sh` is SOURCED by the git hooks.** It defines shell functions
  the hook body calls; nothing else can. (The *agent* guard-rail hooks are a
  different thing entirely, and they are Rust — see `claude-guard`.)
- **`check-branch-not-merged.sh` runs before anything is built.** It is the one
  gate that must never be skippable, on a fresh clone with no toolchain, so it
  cannot be a binary that has to be compiled first.
- **`agent-worktree.sh` is git, `cp`, and package installs** — process
  orchestration, where the shell is the natural glue. It is also the
  implementation whose failure modes were actually paid for; a rewrite would put
  that back at risk in the one place where "reports ready but is not" is
  expensive.
- **`check-remote-recovery.ts` reads Svelte templates.** A real parse of one
  belongs in the ecosystem that has one.
- **`setup-git-keepalive.ts` runs from `prepare`, inside the package install**,
  on every platform including Windows — before any toolchain is guaranteed, and
  where a `.sh` cannot be executed at all.

Everything that is classification, scanning, or rendering is Rust, with tests.

## Install

```bash
# every gate, one lockfile
cargo build --release --manifest-path gates/rust/Cargo.toml

# or put them on PATH
cargo install --path gates/rust/staged-scope
cargo install --path gates/rust/check-test-hangs
cargo install --path gates/rust/fmt-check
cargo install --path gates/rust/rust-effective-diff
cargo install --path gates/rust/render-agent-docs
cargo install --path gates/rust/check-no-id-refs
cargo install --path gates/rust/claude-guard        # the agent guard-rail hooks
cargo install --path gates/rust/layer-boundary-check
cargo install --path gates/rust/forbidden-pattern-check
cargo install --path gates/rust/authority-check
cargo install --path gates/rust/test-script-check
cargo install --path gates/rust/vendor-attribution-check
cargo install --path gates/rust/workspace-isolation-check
cargo install --path gates/rust/contract-set-drift
cargo install --path gates/rust/price-table-check
cargo install --path gates/rust/trophy-check
cargo install --path gates/rust/dev-preflight
cargo install --path gates/rust/task-gates
cargo install --path gates/rust/skill-audit
cargo install --path gates/rust/ci-surface-check
cargo install --path gates/rust/release-notes
cargo install --path gates/rust/pending-button-check
cargo install --path gates/rust/web-bundle-budget
cargo install --path gates/rust/build-output-secret-scan
cargo install --path gates/rust/pr-pipeline
cargo install --path gates/rust/ci-usage
cargo install --path gates/rust/comment-audit
cargo install --path gates/rust/vendor-source
cargo install target-gc                             # its own crate; then: target-gc install
```

Thirty-five members and seven external runtime dependencies: `regex`,
`serde_json`, `proc-macro2`, `sha2` for the guard's content-trust hash,
`aho-corasick` (already in the graph through `regex`) for the secret scan, and
`serde` with `toml` for exactly two crates. `pr-pipeline` and `ci-usage`
deserialize `gh` JSON with `serde` derives; `ci-surface-check` reads a manifest
of arrays of tables and inline tables, which the config subset does not cover.
`tempfile` is a dev-dependency only. Several members declare no dependency at
all, and most of the rest depend only on the in-workspace config reader
([rules/dependency-hygiene.md](../rules/dependency-hygiene.md)). `gates.toml`
itself is read by `gates-config`, a dependency-free reader for the small TOML
subset these gates use, so no gate pulls `toml` + `serde` just to read its own
settings.

The same reasoning keeps HTTP out. The two gates that compare against a remote
document — `contract-set-drift` and `price-table-check` — read LOCAL files and
leave fetching to the caller (`curl` in the hook, an artifact in CI). A gate
that opens its own socket cannot run offline, cannot be tested without one, and
would put a client stack into a workspace a git hook has to build.

```bash
cargo test  --manifest-path gates/rust/Cargo.toml
cargo clippy --manifest-path gates/rust/Cargo.toml --all-targets
```

### Config strings are VERBATIM

`gates-config` does no escape processing: the text between the quotes is the
value. Write a regex the way you would inside a raw string —
`patterns = ["use\s+keyring"]`, **never** `"use\\s+keyring"`.

This is called out because the failure is silent and TOML habit points the wrong
way. The doubled form yields the literal characters `\` `\`, the regex compiles
without complaint, and it matches nothing — so the gate reports every file clean
while checking for something that cannot occur. It was caught here only by
running the real binary against a fixture; every in-process test still passed.

## task gates

The `task-gates` binary orchestrates and runs configured checks, managing their dependencies, enforcing timeouts, and posting results to GitHub.

**Checks run on the author's machine, never in CI.** This implements ADR-093 from the Longhand repository: pull requests are checked locally by `task gates`, and only essential workflows run on GitHub Actions. The binary reads `.gates.toml` at the git root, scopes checks to changed files, runs them in parallel where possible, and posts the result as a commit status so the pull request shows which checks passed.

### Config format

```toml
context = "wolven/gates"            # commit status context; default "wolven/gates"

[[check]]
name = "cargo fmt"
run = ["cargo", "fmt", "--check"]
paths = ["crates/**", "Cargo.lock"]   # optional; absent means always run
needs = ["db"]                         # optional; service names to start first
env = ["KEY=value"]                    # optional; environment variables

[[service]]
name = "db"
run = ["postgres", "--port", "5433"]
ready_tcp = "127.0.0.1:5433"          # wait for TCP before running checks that need this
```

**Arrays of tables** (`[[check]]`, `[[service]]`) enumerate repeating sections. Each check and service becomes an array element and is indexed internally (e.g., `check.0.name`, `check.1.name`).

### Behavior

- Scopes to changed files: `git diff --name-only origin/main HEAD` plus untracked files. `GATES_ALL=1` runs all checks.
- Each check runs with a 300s timeout; on timeout the check and every process it spawned are killed. Output is read while the check runs, so a check that writes more than a pipe buffer cannot stall; on failure or timeout, the last 40 lines are printed under the check's name.
- Before running a check that invokes `cargo`, `dx`, `rustc`, or `bun`, waits up to 240s for any existing compile lock to clear.
- Services are started on demand and reaped after the checks that need them complete.
- Posts a commit status (`success` or `failure`) to GitHub only when the tree is clean and HEAD exists on the remote.
- Exits with status 1 if any check failed.

### Flags

- `--version`: print version and exit
- `--plan`: print which checks would run and why, without running them
- `run` (default): run all selected checks

## Wire it up

1. Copy [`gates.toml`](gates.toml) to your repo root and edit the paths.
2. Copy [`examples/agent-docs.toml`](examples/agent-docs.toml) if you want
   generated agent docs, and write the overlay it points at.
3. Copy [`worktree-seed.conf`](worktree-seed.conf) and declare every gitignored
   thing a fresh worktree needs.
4. Copy [`examples/pre-push`](examples/pre-push) to `.husky/pre-push` and edit
   the per-scope blocks.

## The three failure modes these are shaped around

**A gate that runs nowhere.** Wiring a check into a CI workflow buys visibility,
not enforcement. A gate that runs in neither CI nor the hook is indistinguishable
from one that passes. `check-test-hangs`, `check-remote-recovery`,
`layer-boundary-check`, `forbidden-pattern-check`, `authority-check`,
`test-script-check` and `vendor-attribution-check` all exit **2** when they match
zero files, because a moved directory otherwise turns them into no-ops that
print a tick.

The two shell gates `forbidden-pattern-check` replaces did the opposite: each
printed `… not found — skipping` and exited **0** when its guarded paths were
absent, so a rename retired the rule and nothing said so. `authority-check` goes
one step further and fails when the authority no longer *defines* a marker — a
ban list outliving its subject reads exactly like a clean codebase.

`layer-boundary-check` applies the same idea to its own ceilings: exceeding one
fails, and so does **beating** one. A ceiling nobody tightens stops being a
ratchet and becomes a permanent exemption, under which the next violation slips
in without failing anything.

This bites the gates themselves. Moving the guard rails out of `tests/` and into
this workspace took their tests out of the only CI job that existed, and nothing
would have said so — `.github/workflows/gates.yml` is what puts them back. It
also smoke-tests the real binary, because a broken argument parse passes every
in-process test and still denies nothing.

**A ceiling that gets raised instead of respected.** `GATE_TIMEOUT` may be
lowered and is clamped at 300 — the library does not honour a higher value. A
step that needs more than five minutes is a bug in the step
([rules/timeouts.md](../rules/timeouts.md)). When a gate times out, check the
competing build count before you touch the gate: ten worktrees on twelve cores
once made 300s unreachable for every session at once, with the compiler cache
healthy at a 79% hit rate.

**A cold cache read as a broken gate.** A fresh worktree compiles the whole graph
the first time anything builds in it, and the first thing that does is usually
the capped lint gate — killed before it evaluates a line of your diff. Seed the
build directory (`agent-worktree.sh` does, via a copy-on-write clone) or warm it
once, uncapped, with `hook_warm_compile`.
