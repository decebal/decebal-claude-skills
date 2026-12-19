---
name: posthog-growth
description: Give a bet the same PostHog growth set-up AllSource runs, in phases an agent verifies one by one. Routes the repo's agents to the right PostHog account through one MCP server named `posthog`, then builds a consent-gated posthog-js client, applies the project settings baseline, drafts the activation funnel, first experiment and choice-only survey, adds a server outcome outbox, and verifies it all. Ships a Rust doctor that checks MCP routing in Claude Code and Codex, the client init contract and the project settings. Use when adding PostHog to a bet, wiring analytics consent, funnels, experiments, surveys, session replay or server-side outcome events, when the posthog MCP server points at the wrong account or fails to connect, or when auditing an existing PostHog set-up.
trigger: posthog, product analytics, analytics consent, activation funnel, growth experiment, onboarding survey, session replay, posthog mcp, growth outbox
---

# PostHog growth

One set-up for every bet, copied from AllSource (ADR-027, deployed 2026-12-19)
and the defects its reviewers found. Work the phases in order. Each phase has
a **done-when** that you check by running something; never mark one done from
reading code or from a tool's summary.

## Hard rules

- Keys come from the environment and are referenced by name (`${POSTHOG_API_KEY}`,
  `bearer_token_env_var`). Never read, print, echo or write a key value, never
  put one in a file, and never run a command that resolves one into output.
- Nothing launches without the owner's yes: experiments, surveys and flags are
  created as drafts.
- Core (or the bet's own durable store) is the authority for outcomes; PostHog
  is a derived view that can be replayed.
- Never sent to PostHog: tenant id, email, name, API keys, event payloads,
  free text, query strings or fragments in any URL property.

## Phase 0: account routing

Read [references/accounts.md](references/accounts.md) and
[references/accounts.json](references/accounts.json) (the registry the doctor
loads). Decide which account the repo belongs to: a repo listed under an
account uses it; every other repo uses the default (EU, AllSource org, key in
`POSTHOG_API_KEY`), which is registered globally in both CLIs.

A repo on a separate account gets a repo-level server named `posthog`, which
overrides the global one: `.mcp.json` for Claude Code and
`.codex/config.toml` for Codex (the project must be trusted in Codex). Shapes
are in the reference. Commit example files, never a file that carries a key.

**Done when** the doctor's routing checks pass from the repo root:

```bash
cargo run --quiet --locked --manifest-path <skill>/scripts/Cargo.toml -- \
  check --repo . --only routing
```

It runs `claude mcp get posthog` and `codex mcp get posthog`, compares each
resolved URL and key variable name with the registry, flags a literal token in
either config, and reports only whether the key variable is set. Without the
doctor, run both commands and read only the URL and variable-name lines.

## Phase 1: consent-gated client

Read [references/client.md](references/client.md). It holds the invariants,
the init options, the TypeScript reference for the consent handler, URL and
persisted-store scrubbing, the workspace verdict, flags, survey and replay
gating, and the test matrix to copy (vitest units plus a Playwright suite
against a local PostHog fake).

**Done when** `doctor check --only client` passes, the unit tests and the
Playwright consent suite pass in CI (a job that runs them, not only locally),
and the production browser checks in phase 5 pass.

## Phase 2: project settings baseline

Read [references/settings.md](references/settings.md). Through the `posthog`
MCP server (or the PostHog API with the account's key from the environment),
set: session recording on, console log capture off, network timing in
recordings off, logs product off, conversations off, web vitals on.

**Done when** the values are read back after the write and
`doctor check --only settings` passes against the bet's project id.

## Phase 3: growth instruments, as drafts

Read [references/instruments.md](references/instruments.md). Create the
activation funnel insight (production, non-test, non-backfilled traffic), the
first experiment with the activation metric as its primary metric and its flag
inactive, and an API-type survey with choice and rating questions only,
rendered by the app.

**Done when** each object is read back by id and listed for the owner with
its id; launch only after the owner says yes, then read back its started state.

## Phase 4: server outcome outbox

Read [references/outbox.md](references/outbox.md): outcome events appended
at most once to the bet's own durable store, a forwarder with its cursor in a
CAS store, the erased set read before every page, uuid dedupe, backfill
classes with a dry run, and the test-traffic rules.

**Done when** a test signup produces exactly one outbox event and one PostHog
event under the pseudonymous id with `traffic_role=test`, the forwarder cursor
equals the feed head after a quiet minute, and the backfill dry run has been
reviewed by the owner before the real run.

## Phase 5: verification

Read [references/verification.md](references/verification.md): HogQL checks,
the production browser checks per consent mode, and the ingestion-lag trap
(query by `created_at`, wait minutes before concluding events are missing).

**Done when** every check there has a recorded result (dated evidence in the
bet's runbook), and the doctor's full `check` passes.

## Phase 6: lessons

[references/lessons.md](references/lessons.md) lists every defect AllSource's
reviewers found, one line each with its cost. Read it before phase 1 and
again before asking for review; each line is a check to run against the new
bet.

## Doctor

Rust crate at `scripts/`. Resolve the manifest relative to this `SKILL.md`.

| Command | What it does |
|---|---|
| `check [--repo P] [--account N] [--project-id N] [--only routing,client,settings] [--json]` | all three checks; exit 0 pass, 2 findings, 1 usage error |
| `accounts` | prints the registry |

The settings check reads `GET <api_host>/api/projects/<id>/` through `curl`,
with the URL and the key (from the account's variable) passed as a curl config
on stdin, so the key is never in a process argument list; with the variable unset or no project id it reports
`SKIP ... setup required`. The client check is a text check of the
`posthog.init(` call and the replay mask; it does not follow options spread
from other files, except the replay config, which it looks for repo-wide.
