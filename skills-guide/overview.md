# Skills Overview

Skills extend Claude Code with domain-specific knowledge and workflows. They live in `~/.claude/skills/` (or symlinked from `~/.agents/skills/`).

## Installed Skills

### Development & Automation

| Skill | Purpose | Trigger Phrases |
|-------|---------|-----------------|
| **dev-browser** | Browser automation with Playwright | "go to url", "take screenshot", "fill form" |
| **docker-expert** | Docker builds, security, orchestration | Dockerfile work, container issues |
| **mcp-builder** | Create MCP servers for external APIs | "build mcp server" |
| **bun-testing** | bun:test — mocks, snapshots, coverage, integration | "bun test", "mock.module", "test with bun" |
| **monorepo-expert** | Turborepo + Bun workspaces: pipeline, cache, filters | "turbo.json", "cache miss", "affected packages", "monorepo" |
| **wasm-development** | WebAssembly: Emscripten + wasm-pack, JS boundary, opt/debug | "build WASM", "Emscripten", "wasm-pack", "wasm-bindgen" |
| **protobuf-grpc** | Protobuf/gRPC: buf + protobuf-es, envelope encryption, compat | "proto files", "protobuf", "gRPC", "buf generate" |

### SEO

| Skill | Purpose | Trigger Phrases |
|-------|---------|-----------------|
| **claude-seo** | Evidence-led technical/content/GEO audits with safe Rust static analysis | "SEO audit", "technical SEO", "schema", "sitemap", "traffic drop", "GEO" |
| **aso-lint** | Apple App Store + Google Play metadata, research, visuals, and experiments with Rust linting | "ASO audit", "app keywords", "store listing", "listing experiment" |

### Notion documentation

Five skills that compose: `notion-specification` owns what a page says, `notion-editing` how any page is
changed, `notion-database` schemas and views, `notion-preview` the review gate before a write, and
`notion-diagram` figures. Fill the workspace coordinates in a project-local copy of
`notion-specification`, never in this repo.

| Skill | Purpose | Trigger Phrases |
|-------|---------|-----------------|
| **notion-specification** | Write or maintain a spec in a Notion docs space | "write a spec for X", "document X in Notion" |
| **notion-editing** | Change any page via the connector without silent failures | "update the Notion page", "no matches found" |
| **notion-database** | Rows, schema changes, views, relations | "add a column", "the row isn't showing in the view" |
| **notion-preview** | HTML preview with Previous / Proposed / Diff before writing | "preview this in Notion", "show me the diff before I write it" |
| **notion-diagram** | Inline-SVG diagram as a Notion HTML block | "the Mermaid diagram won't line up", "make this an HTML block" |

### Planning & Design

| Skill | Purpose | Trigger Phrases |
|-------|---------|-----------------|
| **brainstorming** | Explore ideas before implementation | Any creative/feature work (auto-triggers) |
| **ritual** (Spec, Plan) | PRDs, requirements, plans cut into beads; see Task Orchestration | "write prd", "define requirements", "plan this feature" |
| **semantic-isa** | Design an agent's Semantic ISA + deterministic kernel, or write it up accurately | "semantic ISA", "Arbiter-K", "deterministic kernel for an agent" |
| **strategy-lenses** | Nine strategy lenses (recursive 80/20, lever tree, binding constraint, reallocation, 40/70 bold moves) applied to a portfolio of bets | "analyze my bets", "where should I focus", "what should I cut" |
| **report-press** | One-page newspaper-style HTML report, an animated Markdy state or C4 diagram per section, printed by a Rust binary from a Markdown story | "write a report", "one-pager for the team", "HTML report with diagrams" |

### Task Orchestration

| Skill | Purpose | Trigger Phrases |
|-------|---------|-----------------|
| **ritual** | One flow from idea to shipped change: Think, Spec, Plan (cuts the beads in `cn`), Build, Review, Ship, Reflect | "create a prd", "create beads", "work the beads" |

### Engineering Quality

| Skill | Purpose | Trigger Phrases |
|-------|---------|-----------------|
| **rust-clean-architecture** | Layering enforced as a test (domain ← infra); visibility, splits | "which layer", "clean architecture", "split this module", "pub or pub(crate)" |
| **rust-quality** | Workspace clippy/unsafe/rustdoc lint gates + cargo sort | "set up clippy", "workspace lints", "deny unsafe", "cargo sort" |
| **integration-test** | Audit coverage, write un-hangable cross-boundary tests | "audit tests", "test coverage", "write integration tests" |
| **arch** | C4 architecture diagrams in MermaidJS | "draw architecture", "create a diagram", "document system structure" |
| **bundle-analysis** | Bundle size: snapshot/diff/budget, tree-shaking, deps | "check bundle size", "analyze bundle", "size diff", "tree-shake" |
| **security-review** | CSP/crypto/injection/CORS review checklist | "security review", "check for vulnerabilities", "CSP compliance" |
| **perf-review** | App-level hot-path performance review (allocations, blocking, batching) | "review for performance", "hot path review", "performance audit" |

### Backend & Deploy

| Skill | Purpose | Trigger Phrases |
|-------|---------|-----------------|
| **elixir-expert** | Phoenix/OTP: supervision trees, Rustler NIFs, Ecto, releases | "Phoenix", "GenServer", "supervisor", "Rustler NIF", "mix release" |
| **fastify-expert** | Fastify APIs: plugins, lifecycle hooks, JWT, `inject()` tests | "fastify", "route plugin", "preHandler hook", "fastify jwt" |
| **gcp-cloudrun** | Cloud Run deploy/rollback, Terraform, cold-start/OOM debug | "deploy to cloud run", "rollback deployment", "terraform cloud run" |
| **cloudflare-deploy** | Any web project to Workers Static Assets: static/Worker/server triage, zone + DNS + Full (strict), pinned `wrangler.jsonc`, versions upload → canary → rollback, cache checks, storage choice, dated cost; production actions prepared for a human | "deploy to cloudflare", "wrangler.jsonc", "cf-cache-status", "cloudflare rollback", "fly to cloudflare" |

### Meta

| Skill | Purpose | Trigger Phrases |
|-------|---------|-----------------|
| **find-skills** | Discover & install new skills | "find a skill for X", "how do I do X" |
| **forge-prove-it** | Census this repo's gates, then write it a calibrated prove-it reviewer. Ships in the `forge` plugin (`/plugin install forge@decebal-claude-skills`), never under `skills/` | "generate a prove-it", "give this repo a feature reviewer" |
| **posthog-growth** | One PostHog growth set-up per bet: account routing for the `posthog` MCP server, consent-gated client, settings baseline, draft instruments, server outbox, verification, Rust doctor. Ships in the `posthog-growth` plugin for Claude Code and Codex, never under `skills/` | "add posthog to this bet", "posthog mcp wrong account", "activation funnel", "analytics consent" |
| **forge-ticketing** | Census this repo's Jira project, then write it a ticketing skill in house style. Ships in the `forge` plugin, never under `skills/` | "generate a ticketing skill", "forge ticketing for this repo" |

## Skill Locations

```
~/.claude/skills/
├── docker-expert/                 # Direct install
├── brainstorming -> ~/.agents/skills/brainstorming
├── dev-browser -> ~/.agents/skills/dev-browser
├── find-skills -> ~/.agents/skills/find-skills
├── mcp-builder -> ~/.agents/skills/mcp-builder
├── rust-clean-architecture -> ~/.agents/skills/rust-clean-architecture
├── rust-quality -> ~/.agents/skills/rust-quality
├── integration-test -> ~/.agents/skills/integration-test
├── arch -> ~/.agents/skills/arch
├── bun-testing -> ~/.agents/skills/bun-testing
├── monorepo-expert -> ~/.agents/skills/monorepo-expert
├── bundle-analysis -> ~/.agents/skills/bundle-analysis
├── security-review -> ~/.agents/skills/security-review
├── elixir-expert -> ~/.agents/skills/elixir-expert
├── fastify-expert -> ~/.agents/skills/fastify-expert
├── gcp-cloudrun -> ~/.agents/skills/gcp-cloudrun
├── perf-review -> ~/.agents/skills/perf-review
├── wasm-development -> ~/.agents/skills/wasm-development
├── protobuf-grpc -> ~/.agents/skills/protobuf-grpc
├── claude-seo -> ~/.agents/skills/claude-seo
├── aso-lint -> ~/.agents/skills/aso-lint
├── notion-{specification,editing,database,preview,diagram}/  # Direct install
└── semantic-isa/                  # Direct install
```

## Installing Skills

```bash
# From the skills marketplace
npx skills find <keyword>
npx skills add <skill-name> -g -y

# Manual install (symlink from custom location)
ln -s /path/to/skill ~/.claude/skills/skill-name
```
