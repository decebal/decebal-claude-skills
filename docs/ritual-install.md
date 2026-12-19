# What to install so Claude Code and Codex both run ritual-full

One checklist for both agents. Each row names the install step and the check `ritual-full`'s
preflight runs, so a machine that passes this list passes the preflight in either agent.
`ritual-feedback preflight --full` runs those checks and caches the spawning ones that pass in
`~/.ritual/preflight.json` (or `--cache <file>`) until the binary changes; `--recheck` redoes
them. The
step-by-step walkthrough with a worked flow is [ritual, zero to hero](ritual-zero-to-hero.md);
the Codex skills live in [decebal-codex-skills](https://github.com/decebal/decebal-codex-skills).

## Shared by both

| Tool | Install | Check |
|---|---|---|
| Rust toolchain | [rustup.rs](https://rustup.rs) | `cargo --version` |
| GitHub CLI | [cli.github.com](https://cli.github.com), then `gh auth login` | `gh auth status` |
| Chronis `cn` | `cargo install chronis`, then `cn init --toon` once per repo, in its main checkout | `cn --help` exits 0; `.chronis/` in the main checkout |
| allstack | clone [all-source-os/allstack](https://github.com/all-source-os/allstack), then `cargo install --path . --locked` in it | `allstack doctor` exits 0 and prints `"executables_ready": true` (`setup_ready: false` is fine: the ritual never runs `allstack init`) |
| ritual-feedback | `cargo install --locked --git https://github.com/decebal/decebal-claude-skills ritual-feedback` | `ritual-feedback check --help` exits 0 |
| cos (soft) | clone [chief-of-staff-v3](https://github.com/decebal/chief-of-staff-v3), then `task setup` in it (needs [Task](https://taskfile.dev/installation/)) | `cos ritual check --help` exits 0. Only hires use it; missing is reported, not blocking |
| uv | [docs.astral.sh/uv](https://docs.astral.sh/uv/) | `uv --version` |
| graphify | `uv tool install graphifyy` | `graphify --help` exits 0 (126 with `bad interpreter` means reinstall); `graphify-out/` in the repo, built with `/graphify .` |

`allstack check` needs `.allstack/` git-ignored; the ritual appends it to the repo's local
`info/exclude`, never to `.gitignore`.

**EGM is opt-in** and no preflight checks it. Install it only to use it when you ask for EGM:
Claude Code `claude plugin marketplace add google/elephant-goldfish-model`, then
`claude plugin install egm@egm` (check: `claude plugin list` shows it enabled); Codex per EGM's
`docs/codex.md`. The ritual checks the plugin is present before following an EGM skill.

An approval needs only `cn` and `ritual-feedback`: on the user's instruction the agent appends
the `ritual-approved:` line with the digest `ritual-feedback digest <epic>` prints, runs
`cn approve`, and confirms with `ritual-feedback check <epic>`
([spec.md](../skills/ritual/references/spec.md#approve)).

**TypeSafe (soft).** `ritual-feedback decide` answers the flow's in-flow decisions with TypeSafe
Jev. It reads `$TYPESAFE_API_KEY`, else `~/.config/typesafe/key`. Without a key the agent decides
on its own judgment and reports `decide: unavailable`.

## Claude Code

| Tool | Install | Check |
|---|---|---|
| Claude Code | [setup docs](https://code.claude.com/docs/en/setup) | `claude --version` |
| Skills | from this repo: `cp -R skills/<name> ~/.claude/skills/<name>` for `ritual`, `ritual-full`, `semantic-isa`, `pr-proof` (and `ui-refinement` for interface work) | the four folders exist under `~/.claude/skills/` |
| forge plugin (`forge-prove-it`) | `/plugin marketplace add decebal/decebal-claude-skills`, then `/plugin install forge@decebal-claude-skills` | `/plugin` lists `forge` as installed; a forge is never copied under `skills/` |
| claude-guard and skillsync | `cargo install --path gates/rust/claude-guard`, `cargo install --path gates/rust/skillsync`, then `skillsync hooks install` | `command -v claude-guard`; `grep -cE 'claude-guard (infra-guard\|bash-hygiene)' ~/.claude/settings.json` prints 2 or more |
| graphify skill | `graphify install` | `/graphify` is listed in Claude Code |

claude-guard has no `--help`: run without a subcommand it prints its usage and exits 2. A build
older than #97 still denies `cn approve`; rebuild from `main`.

## Codex

| Tool | Install | Check |
|---|---|---|
| Codex CLI | [Codex docs](https://developers.openai.com/codex/cli) | `codex --version` |
| Skills | from decebal-codex-skills: copy or symlink `skills/<name>` into `~/.agents/skills/` for `ritual`, `ritual-full`, `semantic-isa`, `pr-proof`; `forge-prove-it` symlinked from this repo's `plugins/forge/skills/forge-prove-it` (this repo's Codex marketplace, `.agents/plugins/marketplace.json`, lists only `posthog-growth`) | the folders exist under `~/.agents/skills/` (or the repo's `.agents/skills/`) |
| codex-guard | from decebal-codex-skills: `cargo install --path gates/rust/codex-guard`, then register the hooks as its `configs/hooks.json` shows in `~/.codex/hooks.json` and trust them | `command -v codex-guard`; `~/.codex/hooks.json` names `codex-guard infra-guard`, `bash-hygiene` and `pr-guard` |
| graphify for Codex | `graphify codex install` in the repo | the repo's `AGENTS.md` has graphify's section |

codex-guard, like claude-guard, has no `--help`. Codex reads only `AGENTS.md` and never expands
`@` imports, so the skills carry their references as plain paths.

## This machine, 2026-11-12

Checked on the maintainer's macOS machine with the commands above.

| Row | Claude Code | Codex |
|---|---|---|
| Agent | Claude Code 2.1.312 | codex-cli 0.163.0 |
| `cn`, `gh` (logged in), `uv` 0.9.27, `task`, cargo 1.97.1 | ok | ok (shared) |
| Skills | ok: copied from `main` at `cdb489e` | ok: `ritual` and `ritual-full` linked to the decebal-codex-skills checkout; `semantic-isa`, `pr-proof`, `systematic-debugging` present |
| EGM | ok: `egm@egm` 0.1.1 enabled | ok: `egm@egm` enabled in `~/.codex/config.toml` |
| graphify | ok | binary ok; per-repo `graphify codex install` not checked |
| Guard hooks | registered (2 hooks), but the binary predates #97 and denies approval | `codex-guard` hooks registered in `~/.codex/hooks.json` |
| cos | `cos ritual` ok | same binary |

Approval has since moved to `cn` plus `ritual-feedback check`; `cos` is not on its path. One step
remained on this machine before an agent could approve a design the user told it to: rebuild
claude-guard from `main`.
