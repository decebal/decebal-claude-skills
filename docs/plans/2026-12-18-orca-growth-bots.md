# Orca growth bots, December 2026

Eight Orca bots that grow traffic and audience for AllSource, the decebal.dobrica
personal brand and Wolven Tech's ten product bets, run the three newsletters and watch
LinkedIn and X for replies. Each bot's design was proved by a first deliverable made on
18 December before the bot was installed. Companion to
[Orca bot experiments](2026-12-18-orca-bot-experiments.md), which covers the machine
bots (Reviewer, Operator, Janitor) and the `bot-precheck` gate every bot here uses.

## What the evidence showed, 18 December

| Area | Finding | Source |
|---|---|---|
| AllSource | 3,698 search impressions and 12 clicks in 28 days; absent from the MCP Registry, Glama, awesome-mcp-servers and awesome-rust; no Hacker News history | Search Console report of 16 Dec, registry API, list READMEs, HN Algolia |
| Personal site | decebaldobrica.com home page has no link to all-source.xyz; `/newsletter` returns 404 | curl |
| LinkedIn | 10,880 followers; posts reach 82 to 823 impressions, median about 140 | profile analytics, read in Chrome |
| Wolven Tech | company page has 1 follower; wolventech.com has no blog or signup | LinkedIn page, site routes |
| Rust & AI Weekly | 24 issues written; Substack stops at #22, #21 and #23 to #24 never reached it; #20 had 4 views | Substack feed and archive, launch notes |
| Replies | 3 LinkedIn comments and 2 X replies unanswered while both notification filters showed none; the two engagement tasks have not run since 22 September | Chrome, ledger timestamps |

Writing is not the bottleneck anywhere: the newsletters and launch posts exist and are
not reaching readers. The bots therefore spend most effort on finding the places where
the audience already is and on putting finished work in front of the owner as one
approval step.

## The bots

All schedules Europe/Lisbon. Every automation runs Pi with the model named, behind
`bot-precheck`, so a model is called only when its state command reports something new.

| Bot | Job | Model | Schedule | Produces |
|---|---|---|---|---|
| AllSourceScout | threads | OpenRouter free | daily 08:15 | new HN threads on agent memory, each with a disclosed reply draft |
| AllSourceScout | listings | local qwen | Mon 06:00 | reach snapshot (registry, Glama, lists, crates, npm, GitHub traffic) and the next submission packet |
| Founder | founder-brief | local qwen | Tue, Thu 06:15 | two LinkedIn drafts with X variants from merged public PRs and new posts, one site fix |
| Portfolio | portfolio-bet | OpenRouter free | weekdays 00:40 | one bet per run: a verified organic source and an exact contribution draft |
| RustWeekly | rw-harvest | local qwen | daily 05:45 | sourced candidate items for the Monday edition |
| RustWeekly | rw-queue | GPT-6 Luna | Mon, Thu 08:30 | one table of written-but-unpublished issues and the owner action each needs |
| RustWeekly | rw-edition | GPT-6 Luna | Mon 09:00 | the full Monday edition in the bot's own worktree: MDX, Substack HTML, LinkedIn and X copy, launch notes with the claim ledger, an artwork brief; taken over from the Codex Monday automation on 19 December, which is paused |
| AllSourceDispatch | as-harvest / as-edition | OpenRouter free / GPT-6 Luna | daily 06:50 / Thu 10:00 | fortnightly All Source email, LinkedIn and X drafts from shipped changelog |
| WolvenDispatch | wt-harvest / wt-edition | local qwen / GPT-6 Luna | Sun 06:00 / first Tue 10:00 | monthly build-in-public letter with a per-bet number table |
| LinkedInReplyMonitor | dawn digest / day | local qwen / GPT-6 Luna | 06:00 / hourly :30, 09–21 | classified replies; likes and fixed thank-you lines; drafts for the rest |
| XReplyMonitor | dawn digest / day | local qwen / GPT-6 Luna | 06:20 / hourly, 09–21 | same for @ddonprogramming, plus phishing flags |

OpenRouter free carries three jobs with a combined ceiling of 20 of its 50 daily
requests. Local qwen carries the dawn jobs inside the 05:30 to 07:30 window, when the
machine is idle. GPT-6 Luna on the ChatGPT plan carries the jobs that judge claims or
act in public.

## What a bot may do alone

The owner allowed low-risk public acts: the reply monitors like replies to the owner's
posts and post a fixed thank-you line under pure praise, at most 5 a day per network and
once per person per 7 days, never under a comment that holds a question or a claim. Every
other public word (posts, real replies, submissions, newsletter sends) is drafted with
its exact text and waits for the owner. No bot sends a direct message. The reply monitors
drive the owner's signed-in Chrome through a small helper that opens a window of its own, minimizes it once the page has rendered, reads it through the accessibility tree and closes it by its own id. A run is skipped when the owner has used Chrome in the last 120 seconds, so the bot never opens a window under his hands.

## First runs, 18 December

| Run | Model | Result |
|---|---|---|
| RustWeekly rw-queue | GPT-6 Luna | queue table: #21 live on the blog with a Substack draft, #23 only in a Codex worktree, #24 live on the blog and not on Substack. The first run guessed blog slugs and reported 404s; the job now reads slugs from the repository |
| All nine state commands of the six growth and newsletter bots | none | ran from the installed paths; empty where nothing is due |
| Reply monitor state commands | none | read-only against the owner's Chrome: X returned 4 items (2 phishing posts, 1 quote, 1 reply) in 6 s; LinkedIn returned nothing in 13 s, although a manual read that morning found 3 unanswered comments, so the LinkedIn read path is not yet trusted. No like or reply has been clicked yet |
| OpenRouter jobs | Nemotron free | not run on 18 December: the day's 50 requests were spent before install |

## Review, 19 December

| Finding | Change |
|---|---|
| AllSourceScout threads ran on OpenRouter free at 08:18 and judged its one candidate not worth a reply: the first OpenRouter run of this set to complete | none |
| rw-harvest and as-harvest never ran: a job that fires once a day with `--settle` always finds its change younger than the settle time, and the next check is a day later with new output | `--settle` removed from both; it only suits jobs that fire more often than the settle time |
| XReplyMonitor ran 2 completed checks with no public act; one reply draft waits for approval | none |
| LinkedInReplyMonitor read nothing in 8 runs. LinkedIn renders a post's comment count inside a button whose accessibility label is only "Comment", so no accessibility-tree read can see it, and a comment already seen drops out of notifications | li-state reads comments on the owner's posts from the page DOM through AppleScript (`bin/li-js`, `li-expand.js`, `li-read.js`), which needs Chrome's "Allow JavaScript from Apple Events"; the owner chose this over clicking through the accessibility tree. Acts now start from the activity page |
| The weekly posting plan, daily publishing and the Rust & AI Weekly edition were never Orca jobs; they ran as Codex automations. Publishing is moving to a Founder delivery job under a single-owner guard set up from the Codex publishing thread on 19 December | the edition moved to RustWeekly rw-edition; publishing left to that migration so there is one publisher |
| A "Daily thread scan" automation appeared on AllSourceScout on agent claude, duplicating the threads job and spending the Claude seat | removed |

## Review, 20 December

| Finding | Change |
|---|---|
| The Codex "Sunday personal week in review" job had no facts from the owner for the week and, instead of holding as its prompt requires, wrote a first-person post about the agents' own Orca publishing setup, including a design decision the owner never made. The Founder delivery job typed it into an X composer at 19:02 and stopped only because the owner was active in Chrome | post withdrawn in its ledger and the registry; the Sunday job paused |
| The Founder delivery job ran 39 times in its first day and a half on the Codex agent, published nothing, and left its Chrome windows open whenever the owner was active. Its checks confirm text matches the stored copy, not that the copy should go out | job disabled. Publishing is now manual: `post-prep` (Rust, in the marketing repository, launch agent every 5 minutes, no model) opens one page per due calendar entry with the LinkedIn copy, the X thread in order, artwork and alt text, and the owner presses Post |
| XReplyMonitor reported `bot-precheck ack` as an unknown command although the binary accepts it | every job file now calls the absolute path |

## Review, 23 December

| Finding | Change |
|---|---|
| Manual posting produced pages and no posts. The Monday 21 December pages were never built: the Mac slept on battery through both slots, and a page was only made inside its 40-minute window | post-prep prepares pages up to 48 hours ahead at `http://127.0.0.1:3917/` (launch agent `dev.local.post-prep-serve`). The owner approves each one; the approval binds a SHA-256 of the copy, thread, artwork and alt, so any later edit needs a new approval. At the slot, the tick agent posts approved entries through an owned Chrome window by JavaScript from Apple Events, records the confirmed URLs in the campaign ledger, and holds any post it cannot confirm instead of retrying it. No model is in the posting path |
| Both composers were driven end to end in a background window with test content and discarded: X text, thread, image, alt and the Made with AI disclosure; LinkedIn text, image and alt | the post confirmation (toast, with a profile lookup as fallback) is unproven until the first approved post |

## How the week is scored, 25 December

| Bot | Keep if |
|---|---|
| AllSourceScout | at least 2 thread drafts the owner judges worth posting, and at least one listing live |
| Founder | at least 1 of 4 drafts posted; its impressions recorded against the 140 median |
| Portfolio | 5 bet packets with a verified source URL; at least 1 approved |
| RustWeekly | Monday's edition starts from the harvested sources; the backlog table is acted on |
| AllSourceDispatch, WolvenDispatch | issue 1 of each approved or rejected with a reason |
| Reply monitors | no reply to the owner older than 24 hours without a draft in front of him; no thank-you line under a question |
| Local qwen and OpenRouter free | each dawn and OpenRouter job completes at least 5 of 7 runs |

A bot that misses its bar is changed once and run another week, or removed.
