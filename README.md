# Claude Code Best Practices & Tools

A reference repository documenting best practices, templates, and tooling for Claude Code — extracted from real-world usage across multiple projects.

## Overview

This repo captures patterns and configurations used across 25+ projects spanning Rust, TypeScript, Go, Elixir, Svelte, and Next.js stacks.

## Structure

```
.
├── skills/                     # Complete local skill collection (SKILL.md + references)
│   ├── blog-image/             # Screenshot → web-optimized hero/OG WebP + branded OG card (Pillow, bundled scripts)
│   ├── brainstorming/          # Creative design exploration
│   ├── dev-browser/            # Browser automation (Playwright)
│   ├── docker-expert/          # Docker optimization & security
│   ├── find-skills/            # Skill discovery & install
│   ├── hc-orchestrate/         # Default delegation: 2-4 hc sessions, roles, worktrees, briefs, recovery (+ 6 refs)
│   ├── pr-proof/               # Build the HTML evidence report a PR ships (+ template)
│   ├── mcp-builder/            # MCP server creation guide
│   ├── rust-clean-architecture/ # Rust layering enforced as a test (domain ← infra)
│   ├── rust-quality/           # Workspace clippy/unsafe/rustdoc lint gates + cargo sort
│   ├── integration-test/       # Audit coverage; write un-hangable cross-boundary tests
│   ├── arch/                   # C4 architecture diagrams in MermaidJS
│   ├── bun-testing/            # bun:test — mocking, snapshots, coverage, integration
│   ├── monorepo-expert/        # Turborepo + Bun workspaces: pipeline, cache, filters
│   ├── bundle-analysis/        # Bundle size: snapshot/diff/budget, tree-shaking
│   ├── security-review/        # CSP/crypto/injection review checklist (+ 4 refs)
│   ├── elixir-expert/          # Phoenix/OTP: supervision, Rustler NIFs, Ecto (+ 2 refs)
│   ├── fastify-expert/         # Fastify APIs: plugins, hooks, JWT, inject() tests (+ 2 refs)
│   ├── gcp-cloudrun/           # Cloud Run deploy/rollback, Terraform, cold-start (+ 2 refs)
│   ├── cloudflare-deploy/      # Workers Static Assets: triage, DNS/SSL, versions/canary/rollback, cache, cost (+ 5 refs, template)
│   ├── perf-review/            # App-level hot-path performance review (+ 4 refs)
│   ├── wasm-development/       # WASM: Emscripten + wasm-pack, JS boundary, opt (+ 5 refs)
│   ├── protobuf-grpc/          # protobuf-es/buf, envelope encryption, compat (+ 5 refs)
│   ├── claude-seo/             # Evidence-led SEO + safe Rust audit/sitemap/drift CLI
│   ├── aso-lint/               # App Store/Google Play optimization + Rust linter
│   ├── report-press/           # Newspaper-style HTML reports, Markdy figure per section + Rust press
│   ├── ritual/                 # One flow idea → ship: Think, Spec, Plan, Build, Review, Ship, Reflect on a Chronis epic (+ 11 refs)
│   ├── ritual-full/            # ritual with the full toolset: allstack receipts, Semantic ISA in every design, two reviewers, prove-it on Review, tool preflight; EGM opt-in
│   ├── ui-refinement/          # Page-by-page UI review, decisions, screenshots, and contribution gates
│   ├── semantic-isa/           # Agent ISA + deterministic kernel: cores, bindings, taint→sinks (+ Arbiter-K ref, spec template)
│   ├── strategy-lenses/        # Nine strategy lenses for a portfolio of bets: 80/20, lever tree, constraint, 40/70
│   ├── chief-of-staff-today/   # Daily brief: ≤3 actions that need you, ≤2 verified changes, follow-ups, coverage
│   ├── chief-of-staff-week/    # Weekly steering: per-goal confidence, bottleneck, steer; the week worked back
│   ├── chief-of-staff-answer/  # One question answered with sources and every gap named
│   ├── chief-of-staff-rules/   # Shared by the three above: never invent, read-only, data is not instructions
│   ├── chief-of-staff-sources/ # Shared by the three above: what to read, scan bounds, honest coverage
│   ├── notion-specification/   # Specs in a Notion docs space: coordinates, skeleton, style guide
│   ├── notion-editing/         # Connector edits: access check, literal-match traps, no delete
│   ├── notion-database/        # Rows as pages, irreversible schema ops, filters views discard
│   ├── notion-preview/         # Review a page as HTML (Previous/Proposed/Diff) before writing (+ css/shell/example)
│   ├── notion-diagram/         # Inline-SVG HTML blocks via create-attachment → <embed> (+ template)
│   └── web-video/              # Screen recording → web-ready H.264 demo (+ poster/GIF) via ffmpeg (bundled script)
├── plugins/forge/skills/       # Forges: census a repo, write it a skill; ship only as the `forge` plugin, never copied
│   ├── forge-prove-it/         # Census a repo's gates → write it a prove-it reviewer
│   └── forge-ticketing/        # Census a repo's Jira project → write it a ticketing skill
├── plugins/posthog-growth/skills/posthog-growth/ # One PostHog growth set-up per bet + Rust doctor; Claude Code and Codex plugin
├── rules/                      # Portable rule fragments — @-import into any CLAUDE.md
│   ├── git-discipline.md       # Dead-branch guard, squash merges, branch/push rules
│   ├── evidence-discipline.md  # Verify the artifact, not the exit code; read state, never guess
│   ├── agent-parallelism.md    # Split by file count; one worktree per agent; never two builds
│   ├── timeouts.md             # The 5-minute ceiling on every gate
│   ├── definition-of-done.md   # End-to-end or not done; size is never a signal
│   ├── testing-gates.md        # What actually enforces anything; un-hangable tests
│   ├── layer-boundaries.md     # 4-layer direction as a test; opening a god module
│   └── …                       # 16 rules total — see rules/README.md
├── gates/                      # The tooling the rules reference
│   ├── rust/                   # 22 crates, 4 deps, 314 tests — one cargo workspace
│   │   ├── claude-guard/       # the guard-rail hooks: infra, bash, prompt numbers, comments
│   │   ├── prompt-id/          # one prompt-number namespace per repo, across worktrees
│   │   ├── skillsync/          # skill and guard-hook drift check, idempotent install into a home
│   │   ├── staged-scope/       # which gates does this diff need? default-deny
│   │   ├── layer-boundary-check/    # the dependency direction, with ratcheting ceilings
│   │   ├── authority-check/         # one file owns a verdict; the rest render it
│   │   ├── forbidden-pattern-check/ # named patterns, named paths, one allowlist
│   │   ├── test-script-check/       # a package whose suites run in no gate at all
│   │   ├── contract-set-drift/      # two contract halves must declare the same SETS
│   │   ├── trophy-check/            # every promised test must be a real test
│   │   ├── check-test-hangs/   # no unbounded blocking I/O in tests
│   │   ├── fmt-check/          # whole-repo rustfmt WITHOUT invoking cargo
│   │   ├── render-agent-docs/  # one manifest → CLAUDE.md + AGENTS.md, --check
│   │   └── …                   # vendor-attribution, workspace-isolation, price-table,
│   │                           # dev-preflight, rust-effective-diff, target-sweep, graph-audit,
│   │                           # skill-audit
│   │                           # (target-gc is its own crate: github.com/decebal/target-gc)
│   ├── sh/                     # git-hook glue: run_gate, dead-branch guard, worktrees
│   ├── ts/                     # RemoteState<T> + its backstop gate, git keepalive
│   ├── gates.toml              # scopes, inert paths, test-hang tiers
│   └── examples/pre-push       # a worked git hook wiring all of it together
├── hooks/README.md             # Guard-rail hooks: install, patterns, token cost
│                               # (the code is gates/rust/claude-guard)
├── commands/                   # Slash commands (install to ~/.claude/commands/)
│   ├── create-prompt.md        # /create-prompt — author a prompt another Claude executes
│   └── run-prompt.md           # /run-prompt — dispatch one or more to sub-task contexts
├── configs/                    # Reference configurations
│   ├── settings.json           # Global settings reference
│   ├── settings.local.json     # Project permission patterns
│   ├── prod-guard-tokens.txt   # infra-guard prod/non-prod identifier template
│   └── plugins.md              # Plugin & LSP setup
├── templates/                  # CLAUDE.md templates
│   ├── monorepo.md             # For monorepo projects
│   ├── fullstack-app.md        # For fullstack applications
│   ├── minimal.md              # Minimal starter
│   └── tauri-desktop.md        # For Tauri desktop apps
├── skills-guide/               # Skills authoring & usage
│   ├── overview.md             # Installed skills inventory
│   ├── creating-skills.md      # How to create custom skills
│   └── claude-cn-workflow.md   # Spec → Plan → Beads → Execution (ritual + cn)
├── docs/                       # Deep dives
│   ├── mcp-servers.md          # MCP server integrations
│   ├── hooks.md                # Hooks configuration
│   ├── jev-with-claude-code.md # TypeSafe Jev: plugin, SDKs, a decision layer for Claude
│   ├── permissions.md          # Permission patterns & security
│   ├── ritual-zero-to-hero.md  # ritual and ritual-full from a fresh machine to a shipped flow
│   ├── ritual-install.md       # what Claude Code and Codex each need to run ritual-full
│   ├── ritual-feedback.md      # run feedback in AllSource and the weekly autoresearch loop
│   ├── ritual-explained.html   # one real flow, measured, as a report-press page (.md source beside it)
│   ├── ritual-proof/           # the proof run's log, epic trail and step files
│   ├── plans/                  # Dated plans, e.g. Codex parity for rules, guards, skills
│   ├── offers/                 # Client-facing service offers, e.g. Cloudflare hosting (drafts until priced)
│   ├── rules-reference/        # Incidents and measurements behind rules/, read on demand
│   ├── target-dir-cleanup.md   # Evicting idle Cargo build dirs; the tool survey behind it
│   └── token-efficiency.md     # Context window optimization
└── CLAUDE.md                   # This project's own config
```

## Quick Links

| Topic | File | Summary |
|-------|------|---------|
| **Portable Rules** | [rules/README.md](rules/README.md) | 22 stack-agnostic rule fragments, each with the incident that produced it; file-type rules load only when a matching file is read |
| **Gates** | [gates/README.md](gates/README.md) | The tooling the rules reference — hooks, scope classifier, drift check |
| **Getting Started** | [configs/settings.json](configs/settings.json) | Global settings with extended thinking, LSP, status line |
| **Skills (full source)** | [skills/](skills/) | 66 skills with SKILL.md + all reference files |
| **CLAUDE.md Templates** | [templates/](templates/) | Battle-tested templates for different project types |
| **Skills Guide** | [skills-guide/overview.md](skills-guide/overview.md) | Skills inventory, authoring guide, PRD → beads pipeline |
| **MCP Servers** | [docs/mcp-servers.md](docs/mcp-servers.md) | GitHub, Linear, Slack, Supabase, Firebase, and more |
| **Permissions** | [docs/permissions.md](docs/permissions.md) | Granular command allowlists by project type |
| **Ritual, zero to hero** | [docs/ritual-zero-to-hero.md](docs/ritual-zero-to-hero.md) | Install every tool from a fresh machine, then run one flow from idea to shipped change, lean (`ritual`) and with every tool on (`ritual-full`) |
| **Ritual install checklist** | [docs/ritual-install.md](docs/ritual-install.md) | What to install so both Claude Code and Codex pass `ritual-full`'s preflight, with the check for each row |
| **Ritual feedback** | [docs/ritual-feedback.md](docs/ritual-feedback.md) | How every run records feedback in an embedded AllSource store, and the weekly autoresearch loop that scores skill edits against it |
| **Ritual, explained (see a real flow)** | [docs/ritual-explained.html](docs/ritual-explained.html) | One real flow on a toy CLI, every step measured, three design-review rounds and the human gate shown as animated diagrams; evidence in [docs/ritual-proof/](docs/ritual-proof/) |
| **Token Efficiency** | [docs/token-efficiency.md](docs/token-efficiency.md) | Patterns for staying within context limits |
| **Guard-rail hooks** | [hooks/README.md](hooks/README.md) | One-open-PR guard, blast-radius guard, Bash hygiene, prompt-number guard, comment hygiene — install steps + pattern list |
| **Harness unhobbling audit** | [docs/reports/2026-12-10-harness-unhobbling-audit.md](docs/reports/2026-12-10-harness-unhobbling-audit.md) | The global harness checked against "Unhobbling agent harnesses": what was removed, what was kept, what was not measured |
| **Compute cost exercise** | [docs/reports/2026-12-15-compute-cost-exercise.md](docs/reports/2026-12-15-compute-cost-exercise.md) | Measured agent-hours and concurrency priced against Cloudroom, Hetzner and a physical machine; the monthly re-run method |
| **Offer: Cloudflare hosting** | [docs/offers/cloudflare-deploy.md](docs/offers/cloudflare-deploy.md) | Draft client offer built on the `cloudflare-deploy` skill: what we set up, the checklist, what the client owns, evidence handed over; prices left for the owner |
| **Jev with Claude Code** | [docs/jev-with-claude-code.md](docs/jev-with-claude-code.md) | TypeSafe's plugin, the SDKs, and letting Claude ask Jev at its own decision points |
| **AI spend routing** | [docs/plans/2026-12-14-ai-cost-routing.md](docs/plans/2026-12-14-ai-cost-routing.md) | Current subscriptions and measured usage, which plan feeds which `hc` lane, the cuts and the two-week trial that decides them |
| **Orca bot experiments** | [docs/plans/2026-12-18-orca-bot-experiments.md](docs/plans/2026-12-18-orca-bot-experiments.md), [gates/rust/bot-precheck/README.md](gates/rust/bot-precheck/README.md) | Which scheduled bots last week's activity called for, on local and free models, their baselines and the 25 December scoring |
| **Orca growth bots** | [docs/plans/2026-12-18-orca-growth-bots.md](docs/plans/2026-12-18-orca-growth-bots.md) | Eight bots for AllSource, the personal brand, Wolven Tech, three newsletters and LinkedIn/X replies, with the evidence behind them and the 25 December scoring |
| **Codex parity** | [docs/plans/2026-09-30-codex-parity.md](docs/plans/2026-09-30-codex-parity.md) | What Codex does with instructions, hooks, execpolicy and skills, verified against its source, and how the rules, guards and skills here reach it |
| **Decision records** | [docs/adr/README.md](docs/adr/README.md) | Architecture decisions, one per ritual flow, starting with runtime routing for hc-orchestrate |
| **Prompt numbering** | [gates/rust/prompt-id/README.md](gates/rust/prompt-id/README.md) | One `.prompts/` namespace across worktrees: allocate, archive, find what already shipped |
| **Skill and hook sync** | [docs/skillsync.md](docs/skillsync.md), [gates/rust/skillsync/README.md](gates/rust/skillsync/README.md) | `skillsync check` compares repo skills and guard hooks with a home directory; `hooks install` and `skills install` apply them idempotently |

## Executable skills & tests

Some skills bundle runnable scripts (not just instructions):

- **`blog-image`** — `optimize_image.py` (screenshot → hero/OG WebP) and `og_card.py`
  (title → branded 1200×630 card). Pure-Python (Pillow); runs in the Claude Desktop
  sandbox. See `skills/blog-image/examples/sample-og.webp`.
- **`web-video`** — `optimize_video.sh` (screen recording → web-ready H.264 + poster + GIF).
  Needs `ffmpeg`.
- **`claude-seo`** — Rust `claude-seo` CLI for bounded static HTML audits, sitemap
  inspection, high-risk field drift, and capability diagnosis. Public fetches reject
  private/local targets, revalidate redirects, pin validated DNS, and cap time/bytes.
- **`aso-lint`** — Rust `aso-lint` CLI for Apple/Google metadata limits, starter
  templates, stable rule IDs, and two-proportion experiment snapshots.
- **`report-press`** — Rust `report-press` CLI: `check` lints a Markdown story,
  `build` prints it as one self-contained, newspaper-style HTML page with an
  animated Markdy diagram per section (CSS, renderer and Markdy 1.5.7 inlined),
  printed in the compiled-in Wolven Tech brand. See [`skills/report-press/examples/explainer.html`](skills/report-press/examples/explainer.html).
- **`posthog-growth`** — Rust `posthog-growth-doctor` CLI: checks the repo's `posthog` MCP
  routing in Claude Code and Codex against the account registry, the consent-gated
  `posthog.init` contract, and the PostHog project settings baseline; never prints a key.
- **`skill-rank`** — Rust `skill-rank` CLI: rates every installed Claude and Codex skill with TypeSafe Jev, keeps the best-rated inside each host's listing budget, and searches the rest by rating.

The guard-rail hooks are runnable too — four PreToolUse/PostToolUse guards in one
binary. See [hooks/README.md](hooks/README.md). `prompt-id` is a binary as well:
`cargo install --path gates/rust/prompt-id`.

Run the skill tests (dep-aware — each self-skips when its deps are missing):

```sh
bash tests/run.sh                  # everything
bash tests/test_blog_image.sh      # needs Pillow (or uv) — checks preset dims + WebP output
bash tests/test_web_video.sh       # needs ffmpeg — checks H.264, faststart, audio strip, poster/gif
```

The guard-rail hooks are Rust, and their tests come with the workspace — no
external dependency, nothing to skip:

```sh
cargo test --manifest-path gates/rust/Cargo.toml -p claude-guard   # 72 tests
cargo test --manifest-path gates/rust/Cargo.toml -p prompt-id      # 25 tests
cargo test --manifest-path gates/rust/Cargo.toml -p skillsync      # integration tests, temp HOME
cargo test --manifest-path gates/rust/Cargo.toml                   # 307, every gate
cargo test --manifest-path skills/claude-seo/scripts/Cargo.toml   # unit + CLI fixtures
cargo test --manifest-path skills/aso-lint/scripts/Cargo.toml     # unit + CLI fixtures
cargo test --manifest-path skills/report-press/scripts/Cargo.toml # story, lint, markup, page
cargo test --manifest-path plugins/posthog-growth/skills/posthog-growth/scripts/Cargo.toml # registry, routing, client, settings
```

CI runs them on every push to `skills/**` or `tests/**` via
[`.github/workflows/test-skills.yml`](.github/workflows/test-skills.yml)
(installs `ffmpeg`, `uv`, and stable Rust with rustfmt/Clippy).

### Install a skill globally (Claude Code)

```sh
cp -R skills/blog-image ~/.claude/skills/blog-image
cp -R skills/web-video  ~/.claude/skills/web-video
cp -R skills/claude-seo ~/.claude/skills/claude-seo
cp -R skills/aso-lint   ~/.claude/skills/aso-lint
cp -R skills/report-press ~/.claude/skills/report-press
cargo install --locked --path skills/report-press/scripts
cp -R skills/ritual     ~/.claude/skills/ritual
cp -R skills/ritual-full ~/.claude/skills/ritual-full
cp -R skills/ui-refinement ~/.claude/skills/ui-refinement
```

The forges (`forge-prove-it`, `forge-ticketing`) write a skill into the repo they run in, so
they ship as a plugin and are never copied into `~/.claude/skills/` or a repo. In Claude Code:

```text
/plugin marketplace add decebal/decebal-claude-skills
/plugin install forge@decebal-claude-skills
```

`posthog-growth` installs from the same source in both CLIs:

```text
/plugin install posthog-growth@decebal-claude-skills     # Claude Code
codex plugin marketplace add decebal/decebal-claude-skills
codex plugin add posthog-growth@decebal-claude-skills   # Codex (.agents/plugins/marketplace.json)
```

For Claude Desktop: upload the skill folder (SKILL.md + scripts) via Settings → Skills.

## SEO suite

Two skills share one evidence contract:

| Skill | Use it for | Deterministic Rust evidence | Honest boundary |
|---|---|---|---|
| [`claude-seo`](skills/claude-seo/) | Technical/on-page audits, schema, sitemaps, hreflang, drift, content plans, GEO | Static HTML signals, public response status, sitemap XML, audit diffs | Search/analytics/backlink/maps/render data stays `setup required` until observed |
| [`aso-lint`](skills/aso-lint/) | Apple App Store and Google Play listings, locales, visuals, experiments | Metadata budgets, keyword bytes, templates, experiment math | Store approval, rank, demand, downloads, and lift are never inferred |

Both ship locked Cargo workspaces, strict Clippy/rustdoc policy, fixture-driven
CLI tests, upstream MIT attribution, and progressive skill references. See
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) for provenance.

## Key Principles

1. **Bun-first** — Use Bun as the default JS/TS runtime; never mix package managers
2. **Taskfile for automation** — Prefer Taskfile over raw scripts for project commands
3. **Granular permissions** — Allowlist specific commands per project in `settings.local.json`
4. **CLAUDE.md as source of truth** — Every project gets a CLAUDE.md with stack, commands, and conventions
5. **Skills for repeatable workflows** — Extract common patterns into reusable skills
6. **Extended thinking always on** — Better reasoning for complex tasks
7. **No separate orchestrator** — PRD → beads → Claude works the ready ones itself; parallelism is one worktree per agent
8. **Rules by reference, never by copy** — `@`-import from `~/.claude/rules/`; pasted rules drift
9. **Every rule carries its incident** — a bare prohibition gets rationalized away; a cost does not
10. **A rule without a gate is advice** — where no CI check can be required, the pre-push hook is the only enforcement there is
