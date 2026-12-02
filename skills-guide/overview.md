# Skills Overview

Skills extend Claude Code with domain-specific knowledge and workflows. They live in `~/.claude/skills/` (or symlinked from `~/.agents/skills/`).

## Installed Skills

### Development & Automation

| Skill | Purpose | Trigger Phrases |
|-------|---------|-----------------|
| **dev-browser** | Browser automation with Playwright | "go to url", "take screenshot", "fill form" |
| **typescript** | TS performance, tsconfig, type errors | "optimize typescript", TS error codes |
| **bun-development** | Bun runtime, migration from Node | Working with Bun projects |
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
| **feature-spec** | PRDs, requirements, scope management | "write prd", "define requirements" |
| **create-plans** | Hierarchical Claude-executable project plans; ships `/create-prompt` + `/run-prompt` | "plan this project", "create-prompt", "phase plan" |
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
| **systematic-debugging** | Diagnose-before-fix workflow; two-tier triage → deep dive | "debug this", "why is this failing", "troubleshoot", "diagnose" |
| **bundle-analysis** | Bundle size: snapshot/diff/budget, tree-shaking, deps | "check bundle size", "analyze bundle", "size diff", "tree-shake" |
| **security-review** | CSP/crypto/injection/CORS review checklist | "security review", "check for vulnerabilities", "CSP compliance" |
| **perf-review** | App-level hot-path performance review (allocations, blocking, batching) | "review for performance", "hot path review", "performance audit" |
| **explain-module** | Structured module explanation: file:line, data-flow + dependency Mermaid | "how does X work?", "explain the Y module", "walk me through" |

### Backend & Deploy

| Skill | Purpose | Trigger Phrases |
|-------|---------|-----------------|
| **elixir-expert** | Phoenix/OTP: supervision trees, Rustler NIFs, Ecto, releases | "Phoenix", "GenServer", "supervisor", "Rustler NIF", "mix release" |
| **fastify-expert** | Fastify APIs: plugins, lifecycle hooks, JWT, `inject()` tests | "fastify", "route plugin", "preHandler hook", "fastify jwt" |
| **gcp-cloudrun** | Cloud Run deploy/rollback, Terraform, cold-start/OOM debug | "deploy to cloud run", "rollback deployment", "terraform cloud run" |

### Meta

| Skill | Purpose | Trigger Phrases |
|-------|---------|-----------------|
| **find-skills** | Discover & install new skills | "find a skill for X", "how do I do X" |
| **skill-creator** | Guide for authoring new skills | "create a new skill" |
| **forge-prove-it** | Census this repo's gates, then write it a calibrated prove-it reviewer | "generate a prove-it", "give this repo a feature reviewer" |

## Skill Locations

```
~/.claude/skills/
├── typescript/                    # Direct install
├── bun-development/               # Direct install
├── docker-expert/                 # Direct install
├── skill-creator/                 # Direct install
├── brainstorming -> ~/.agents/skills/brainstorming
├── dev-browser -> ~/.agents/skills/dev-browser
├── feature-spec -> ~/.agents/skills/feature-spec
├── find-skills -> ~/.agents/skills/find-skills
├── mcp-builder -> ~/.agents/skills/mcp-builder
├── rust-clean-architecture -> ~/.agents/skills/rust-clean-architecture
├── rust-quality -> ~/.agents/skills/rust-quality
├── integration-test -> ~/.agents/skills/integration-test
├── arch -> ~/.agents/skills/arch
├── systematic-debugging -> ~/.agents/skills/systematic-debugging
├── bun-testing -> ~/.agents/skills/bun-testing
├── monorepo-expert -> ~/.agents/skills/monorepo-expert
├── bundle-analysis -> ~/.agents/skills/bundle-analysis
├── security-review -> ~/.agents/skills/security-review
├── elixir-expert -> ~/.agents/skills/elixir-expert
├── fastify-expert -> ~/.agents/skills/fastify-expert
├── gcp-cloudrun -> ~/.agents/skills/gcp-cloudrun
├── explain-module -> ~/.agents/skills/explain-module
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
