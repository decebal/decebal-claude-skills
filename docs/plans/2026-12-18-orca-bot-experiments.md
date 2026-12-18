# Orca bot experiments, 18–25 December 2026

Which scheduled bots are worth keeping, chosen from last week's activity and run on
free models for one week against measured baselines. Part of the spend trial in
[AI spend routing](2026-12-14-ai-cost-routing.md).

## Evidence: where the owner was the bottleneck

Window: 11–17 December 2026, Europe/Lisbon. Sources: top-level Claude Code session
logs under `~/.claude/projects` (subagent logs excluded) and Codex session logs under
`~/.codex/sessions`.

Of 1,249 prompts sent to Claude Code sessions, 824 came from other agents
(hc relays, brief dispatches, eval probes). The owner typed 327 and pasted another 98
by hand. Of 2,633 user-role Codex messages, about 2,500 are Codex's approval reviewer
replaying session history, so Codex carried scheduled work, not typed requests.

| Recurring owner action, 11–17 Dec | Count | Bot that could own the step |
|---|---|---|
| Pasting an hc notification (`<hc from=…>`) into another session | 98 | Dispatcher |
| Bare nudge: `go`, `continue`, `next`, `status`, `keep going` | 37 | Dispatcher |
| `merged` followed by clean up, deploy, install or release | 35 | Janitor (clean-up half only) |
| `clean up` on its own | 12 | Janitor |
| Production check: "latest state in production", "status on …", "monitor …" | 11 | Sentinel |
| SEO audits of the 12 portfolio sites, run by hand on 16 Dec | 12 | Nightly SEO audit |

Not handed to a bot: deploys and releases (25), "open it in the browser / start the
app so I can review" (15) and merge-conflict work (8). They need judgement on code or
a human looking at a UI, and a wrong deploy costs more than the prompt it saves.

Machine load from the `agent-usage` sampler (724 samples, 5-minute interval) decided
where each bot's model runs. Load averages 2.3 between 05:00 and 07:59 on 12 cores,
14.4 at 09:00 with peaks of 65, and up to 260 in the evening. On 17 December the local
model failed twice in the daytime: the MLX build hit the macOS GPU watchdog
(`kIOGPUCommandBufferCallbackErrorImpactingInteractivity`) and the GGUF build could
not load at load 56 with memory full.

## The bots

Three bots, one per model pool, so none competes for another's capacity.

**Reviewer**, Pi on local Ollama `qwen3.6-64k`, runs only in the 05:30–07:30 window.
No request cap, and nothing leaves the machine.

| Automation | Schedule | Writes |
|---|---|---|
| Lane reviews (affiliate, digital, dropshipping) | Mon, Tue, Wed 05:30 | a dated receipt in the lane folder |
| Valuation Ledger guide recheck | Thu 05:30 | a findings file in the bot folder |
| Nightly SEO audit, one site per day in rotation | daily 06:30 | a report in the bot folder |

**Operator**, Pi on `xai/grok-4.7` through the Grok subscription login. It started on
OpenRouter's free `nvidia/nemotron-3-ultra-550b-a55b:free`, whose 50 requests a day ran
out by 10:00 on the first day: the Dispatcher's state changed 11 times between 08:00 and
10:30, and a run that hit the limit lost its change because the precheck had already
saved it. Every automation is gated by
[`bot-precheck`](../../gates/rust/bot-precheck/README.md): the model runs only when the
state command's output changed, the change stays pending until the bot acknowledges it,
and the Dispatcher's change must hold for 10 minutes first. The Sentinel's state command
retries failing sites and resolves their DNS itself, so the model only writes the report.

| Automation | Schedule | State command output | The bot's job |
|---|---|---|---|
| Dispatcher | every 15 min, 08–23 | blocked hc terminals | one line per terminal: permission, question or stuck, and what it needs |
| Sentinel | every 30 min | `all sites ok`, or each site still failing after two retries with its code and DNS answer | report sites down and recovered |

**Janitor**, Pi on `openai-codex/gpt-6-luna` through the ChatGPT plan. It is the only
job that deletes anything, so it has its own bot and a stronger model.

| Automation | Schedule | State command output | The bot's job |
|---|---|---|---|
| Janitor | hourly, 09–23 | the owner's PRs merged in the last 2 days | remove clean, pushed, idle worktrees of merged branches; remove finished terminals in them |

Limits written into each bot's memory: the Dispatcher never sends keys or answers for
the owner; the Janitor never uses `--force`, never deletes a branch and never touches a
dirty or unpushed worktree or one with a live terminal in it; no bot deploys, pushes or
merges.

## First runs, 18 December

| Run | Model | Requests | Result |
|---|---|---|---|
| Dispatcher | Nemotron free | 3 | 17 s; named the one blocked terminal and its question correctly |
| Sentinel | Nemotron free | 5 | 17 s; all 12 sites ok, matching a manual curl |
| Janitor | GPT-6 Luna (the free cap was spent) | 7 | removed 2 worktrees, both of merged PRs, clean and pushed; left a dirty one and an unpushed one with the reason |
| Affiliate lane review, 17 Dec | local qwen3.6 MLX | 17 | receipt cited the new evidence the earlier free-model runs missed |
| Valuation recheck, 18 Dec 00:10 | Nemotron free | 42 | findings written; used most of the day's free cap |
| Sentinel, 18 Dec 11:08 | Grok 4.7 | 4 | read the new state, acknowledged it, "All sites ok." |
| Janitor bot, 18 Dec 11:18 | GPT-6 Luna | 11 | removed the worktree of merged PR #2328 and kept its branch; left a dirty one. `git worktree remove` left 555 MB of ignored files and the bot ran `git worktree prune`, which its job now forbids |

## How the week is scored, 25 December

Re-run the extraction over 18–24 December and compare with the baselines above.

| Bot | Keep if |
|---|---|
| Dispatcher | pasted hc notifications fall below 49 and bare nudges below 19 (half), and no digest line was wrong when checked against `hc read` |
| Sentinel | every site outage of the week was flagged within 30 minutes, with no false alarm left unexplained |
| Janitor | no "merged, clean up" prompts, and no worktree with uncommitted or unpushed work removed (check `git worktree list` and the run log) |
| Reviewer night shift | 5 of 5 lane and valuation runs and at least 6 of 7 SEO runs complete on the local model, with receipts that cite evidence dated after the previous receipt |
| Operator budget | no run failed on a rate limit, and no change given up after 3 runs without an ack |

A bot that misses its bar is changed once and re-run for a week, or removed.
