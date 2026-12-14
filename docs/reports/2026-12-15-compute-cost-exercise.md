# Compute cost exercise, December 2026

Question: is extra agent capacity cheaper as Cloudroom cloud, an `hc` remote
VPS, or a physical machine? Run monthly; the method and inputs are below.

This is a separate line from the AI bill. Subscriptions pay for tokens; every
option here pays only for the machine the agents and builds run on. None of
them lowers the subscription spend in
[the routing plan](../plans/2026-12-14-ai-cost-routing.md).

## Usage, measured 2026-11-15 to 2026-12-15

From Claude Code and Codex session logs via
[`agent-usage usage`](../../gates/rust/agent-usage/README.md) (first and last
timestamp per session, idle tails capped at 8 h). Wall time, not CPU time: an
agent mostly waits on the model, so these hours overstate the compute needed.

| Measure | Value |
|---|---|
| Top-level agent-hours, Claude Code | 2,161 |
| Agent-hours, Codex | 453 |
| Subagent hours (in-process, need no machine of their own) | 620 |
| Active hours per day, median | 18.6 |
| Concurrent top-level sessions: p50 / p90 / p99 / max | 4 / 12 / 29 / 48 |
| Lane-hours above 3 concurrent (the local build cap, 12 cores ÷ 4) | 1,589 |
| Lane-hours above 4 / 8 / 12 concurrent | 1,303 / 632 / 340 |

The overflow worth moving off the laptop is about **1,600 lane-hours a month**,
spread across 18–19 hours a day. Anything that bills per hour of agent time
pays for all of it; anything that bills a flat month does not care.

## Prices, fetched 2026-12-15

- Cloudroom: about 100 Cloud Credits per agent-hour. Pro $50 = 55,000 credits
  (~550 h); Super $150 = 180,000 (~1,800 h). USD, not converted.
- Hetzner Cloud, HEL1, excl. VAT, hourly billing capped at the monthly price.
  Converted at the ECB reference rate 1 EUR = 0.83538 GBP (14 Dec 2026).
- Framework Desktop (UK, incl. VAT): Ryzen AI Max+ 395 64 GB £1,959, 128 GB
  £3,449, plus 1 TB SSD £235. Both listed out of stock.
- Apple Mac mini / Mac Studio: prices not readable from apple.com/uk (rendered
  client-side). Treated as a breakeven below.
- Electricity: Ofgem cap 26.32 p/kWh to 31 Dec 2026, 32.69 p/kWh from
  1 Jan 2027; the later rate is used.

## Monthly cost at measured usage

Physical machines amortised over 36 months, no resale value, power at an
assumed 60 W average draw for the Framework (43.2 kWh/month). The power figure
is an assumption, not a measurement.

| Option | Covers | £/month |
|---|---|---|
| Cloudroom Free | ~10 of 1,589 h | 0 |
| Cloudroom Pro | ~550 of 1,589 h | $50 |
| Cloudroom Super | all 1,589 h | $150 |
| Hetzner CPX62, 16 shared vCPU / 32 GB, 24/7 | ~9 lanes + builds, noisy neighbours | 92.72 |
| Hetzner CCX33, 8 dedicated vCPU / 32 GB, 24/7 | ~6–8 lanes + builds | 98.57 |
| Hetzner CCX43, 16 dedicated vCPU / 64 GB, 24/7 | p90 concurrency + builds | 196.31 |
| Framework Desktop 64 GB (£2,194) | ~9 lanes + builds, local models up to ~40 GB | 75.06 (60.94 + 14.12 power) |
| Framework Desktop 128 GB (£3,684) | same, plus larger local models | 116.45 (102.33 + 14.12 power) |
| Mac mini M5 Pro 64 GB | price unknown | breakeven below |

Breakeven for a Mac: to undercut a 24/7 CCX33 (£98.57) over 36 months at an
assumed 30 W (£7.06/month power), the Mac must cost under **£3,294**.

## Reading

- **Per-hour cloud loses at this volume.** 18–19 active hours a day means a VPS
  runs effectively 24/7, so hourly billing saves nothing and Cloudroom needs
  Super to cover the overflow.
- **A physical box is the cheapest flat cost and the only one that compounds.**
  It also runs local and abliterated models with private data, which no cloud
  option here is allowed to do, and it has no meter.
- **The 64 GB Framework is the price leader** at about £75/month, if stock
  returns. A Mac wins only below the breakeven.
- **Cloudroom Free and an hourly Hetzner box stay useful as burst capacity**
  for days with p99 concurrency (29 sessions), not as the base.

## Worth investigating before buying

1. **Actual CPU and RAM per lane.** The hours above are wall time. The first
   `agent-usage sample` (2026-12-15) found 19 live lanes using 1.33 cores and
   7.5 GiB between them; p90 per lane was 31.6 % CPU and 0.55 GiB. If a week
   of samples holds that shape, agents need RAM and slots, not cores, and the
   cores go to builds. Sampling runs every 5 minutes until 2026-12-22 to
   `~/.local/state/agent-usage/samples.jsonl`; `agent-usage samples` summarises
   it.
2. **Apple UK prices** for Mac mini M5 Pro 64 GB and Mac Studio M5 Max 64 GB,
   against the £3,294 breakeven.
3. **Hetzner dedicated servers (AX line, server auction).** Not priced here;
   usually cheaper per dedicated core than Cloud CCX.
4. **Framework Desktop stock** and delivery date.
5. **Measured power draw** of the chosen box under lane load.

## Re-running monthly

Run `agent-usage usage --days 30 --until <first of the month>` and
`agent-usage samples --in ~/.local/state/agent-usage/samples.jsonl`, refresh
the four price sources above, and update this report's tables. Decide against
the trial results in the routing plan.
