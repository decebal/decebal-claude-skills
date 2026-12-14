# AI spend: route by tier, then cut seats

Goal: lower the monthly AI bill without lowering review standards or delivery pace.
Method: move bulk agent work off the two Claude seats onto cheaper harnesses
(`pi`, `opencode`, `crush`, local models), measure for two weeks, then cancel what
the measurements show is idle.

## Current spend

| Subscription | Price | Note |
|---|---|---|
| Claude Max 20x | ×2, price not recorded here | the frontier seat; orchestrator and reviewer |
| ChatGPT Pro | £200/mo | Codex CLI |
| Grok Premium | £30/mo | |
| Google AI Plus (2 TB) | £79.99/yr (£6.67/mo) | storage plus Gemini |
| Cloudroom | Free | 1,000 Cloud Credits/mo |

Known, excluding Claude: **£236.67/mo**. Proposed upgrades under consideration:
Cloudroom Pro ($50/mo plus tax) and Google AI Ultra (£79.99/mo), together about
+£120/mo.

## Usage, measured 2026-12-14

Counted from session files on the M2 Max (64 GiB) workstation. Counts include
subagent sessions; token cost per tool was not measured (`ccusage` was not run).

| Source | Sessions |
|---|---|
| Claude Code, November | 8,637 |
| Claude Code, 1–14 December | 12,720 |
| Codex, 1–14 December | 1,118 (none before December) |
| Grok, Gemini | not visible locally |

Installed harnesses: `claude`, `codex`, `pi`, `omp`, `opencode`, `crush`, `amp`,
`grok`, `hc`. Local inference: `ollama` (only `qwen2.5:3b` pulled) and
`llama-server`. `gemini` CLI is not installed.

## What each subscription can feed

`pi` signs in to several plans directly
(`@earendil-works/pi-coding-agent/docs/subscriptions.md`):

| Plan | pi provider | Usable as an `hc` lane |
|---|---|---|
| ChatGPT (Go, Plus, Pro) | `openai-codex`, `openai` | yes, on the plan's Codex limits |
| SuperGrok or X Premium | `xai` | yes |
| Google AI Ultra | `google-ai-ultra` | yes, but requests fall under Google's Unpaid Services terms: prompts may be logged and reviewed. Not for client or proprietary code |
| Kimi Code, Z.AI GLM Coding Plan, OpenCode Go, Qwen Token Plan | various | yes; flat-rate coding plans, prices not checked here |
| Claude | none | Claude stays in Claude Code |
| OpenRouter, local `llama-server`/Ollama | `openrouter`, custom `models.json` entry | yes, per token or free |

Cloudroom's credits pay only for its cloud VMs (about 100 credits per agent-hour);
inference stays on your own plans. Local threads are free on every tier. Its core
is Apache-2.0 and self-hostable on an Ubuntu 24.04 server.

## Routing

| Tier | Work | Where |
|---|---|---|
| Frontier | design, planning, review, hard debugging, the `hc` orchestrator | one Claude Max seat |
| Plan-backed lanes | builder and tester lanes on well-understood ("rock") work | `pi` on `openai-codex` or `xai` |
| Per-token lanes | overflow when plans hit limits | `pi` or `opencode` on OpenRouter (DeepSeek, Qwen3-Coder, GLM, Kimi) |
| Local | private data, throwaway scripts, commit messages, summaries | Ollama `qwen3-coder:30b` (Qwen3-Coder-30B-A3B, Q4, about 19 GB) with a 64k context |
| Abliterated | security research stock models refuse; private data | local first; see below |

Review stays on Claude whatever model wrote the code. Gates and the definition of
done do not change per model. The lane mechanics are in
[`skills/hc-orchestrate/SKILL.md`](../../skills/hc-orchestrate/SKILL.md#pick-the-harness-per-lane).

## Abliterated models

Use: security research that stock models refuse, and private data that must not
reach a third-party API. Not for building or reviewing code: removing refusals
costs reasoning quality, and review stays on Claude.

- **Local is the default.** Both uses favour the workstation: nothing leaves it.
  Model: `huihui_ai/Qwen4-abliterated:35b-a3b-UD-IQ4_XS` (32.9 GB, tool calls
  supported), registered under the `ollama` provider in
  `~/.pi/agent/models.json` like Qwen3-Coder. With both loaded, about 51 GB of
  the 64 GiB is in use; Ollama evicts one when the other is requested.
- **Model store on the external drive.** `~/.ollama/models` is a symlink to
  `/Volumes/OllamaModels/models`, an APFS sparsebundle stored on the exFAT
  drive at `/Volumes/Extreme Pro/ollama-models.sparsebundle`. APFS is required:
  split GGUF models (the Qwen4 build is two shards) are joined with hard links,
  which exFAT rejects with `operation not supported`. The launch agent
  `~/Library/LaunchAgents/dev.local.ollama-models-mount.plist` attaches the
  image at login and whenever a volume mounts. With the drive unplugged the
  local tier is down and lanes fall back to a plan-backed provider.
- **Load time.** The drive links at 10 Gb/s (USB 3.2 Gen 2x2 falls back to
  Gen 2 on a Mac). The tool-call smoke test took 89 s on the abliterated model,
  most of it reading 32 GB. A Thunderbolt 4 / USB4 NVMe enclosure (40 Gb/s,
  APFS) would cut the load to about a third and remove the disk image.
- **Cloudroom GPU only for models that do not fit locally.** Cloudroom's public
  pages list no hosted models; inference is bring-your-own. Its author's video
  "Qwen 4, but 100% uncensored" (David Ondrej) shows the model, but its
  transcript was not read here, so how Cloudroom serves it is unconfirmed. If it
  runs on a Pro H100/B200 VM, serve it with an OpenAI-compatible server and add
  it to pi as its own provider. That sends prompts to a rented machine and keeps
  thread history (7 days Free, 1 year Pro), so it does not meet the private-data
  use; security research only.

## Decisions

1. **Do not buy Google AI Ultra (£79.99/mo).** The only coding use found is pi's
   `google-ai-ultra` provider, whose terms allow Google to review prompts. Keep
   AI Plus for storage.
2. **Stay on Cloudroom Free until the 1,000 credits (about 10 agent-hours) run
   out in a month.** Pro buys cloud VMs, not tokens. Its real value is taking
   builds off the workstation, where the `cores / 4` build cap limits lanes. A
   self-hosted Cloudroom core, or `hc run --on <machine>` against a VPS, buys
   the same relief; compare both before paying.
3. **Keep Grok Premium only if `pi --provider xai` lanes carry real work** in the
   trial. Otherwise cancel (£30/mo).
4. **Downgrade ChatGPT Pro to Plus if the trial shows no Codex limit hits on
   Plus-sized usage.** Largest known line item (£200/mo).
5. **Cancel the second Claude Max seat if rate-limit hits on the remaining seat
   stay rare** once builder lanes run on other harnesses.

## Trial: 2026-12-15 to 2026-12-28

Baseline the first week, then record weekly:

- Claude rate-limit hits per seat
- Codex limit hits
- PRs landed
- review rework: fix commits after review
- OpenRouter spend
- Cloudroom credits used

Cut a seat only if PRs landed and rework hold steady against the baseline.

## Setup checklist

- [x] `pi` → `/login openai-codex`; `/login xai` (2026-12-15; a grok-4.7 lane via xai made this edit)
- [ ] `OPENROUTER_API_KEY` in the keychain, wired with a `!security` command in `~/.pi/agent/auth.json`
- [x] `ollama pull qwen3-coder:30b`, then derive `qwen3-coder-64k` with `PARAMETER num_ctx 65536` (Ollama's default context is too small for an agent loop); add it under `ollama` in `~/.pi/agent/models.json` with `api: "openai-completions"`
- [x] Local lane through `hc run ... pi -ns -ne --no-mcp --provider ollama --model qwen3-coder-64k`: read the file, counted the table, reported with `hc send` (2026-12-14). Without `-ns -ne --no-mcp` it printed tool calls as text and stalled
- [x] Launch one builder lane through `hc run ... pi --provider openai-codex` and confirm it reports back (2026-12-15, gpt-6.1-sol via openai-codex)
- [x] Pull an abliterated model for the security-research tier: `qwen4-abl-64k` (from `huihui_ai/Qwen4-abliterated:35b-a3b-UD-IQ4_XS`) read the file through pi's tool and answered `ROWS=5` (2026-12-15)
- [ ] Check the abliterated model on a real security-research task

## Not checked

- Claude Max tier and price per seat
- ChatGPT Plus UK price and its Codex limits against current usage
- Prices of Kimi Code, Z.AI GLM, OpenCode Go and Qwen plans
- Token cost per tool; session counts stand in for it
