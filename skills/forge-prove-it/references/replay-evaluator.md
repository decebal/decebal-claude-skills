# G6b — the replay evaluator the emitted skill ships with

A forged reviewer's verdict rule, tiers and caps are claims about how it behaves on this repo's
PRs. The evaluator is how those claims get measured: it replays the emitted skill on PRs whose
outcome is already known, and on seeded blockers, and reports whether each came back the colour
it should. Every later change to the skill's wording is measured with it.

Example throughout: the evaluator one production repo shipped with its forged reviewer
(`tools/prove-it-eval/verdict.mjs`, `verdict-corpus.json` and `seeds/`), merged 2026-12-09.
Numbers below come from that repo's write-up.

## What G6 writes

| File | Holds |
|---|---|
| `{{eval_dir}}/corpus.json` | the labelled units: merged PRs, docs-only commits, seeds |
| `{{eval_dir}}/seeds/*.diff` | one diff per seeded blocker, against a pinned trunk sha |
| `{{eval_dir}}/<runner>` | the replay runner, in a language the repo already runs scripts in |
| `{{eval_dir}}/README.md` | how to run it, what each gate means, the cost of one run |

`{{eval_dir}}` defaults to the repo's existing tools directory (`tools/<skill-name>-eval/` when
`tools/` exists), outside the skill directory: a skill directory gets vendored and published, and
the corpus is the repo's own history.

**The evaluator is not a gate.** It calls a model, it costs money (the example: about $5 a
run), and its result varies run to run. A person runs it when the skill changes. It is never wired
into a hook or a PR check, and discipline 13 (ships no gate script) is unchanged. The forge writes
it and does not run it.

## The corpus

Three kinds of unit. Each carries `id`, `kind`, `title`, `expect` (`red` | `yellow` | `green`) and
`why`: the reason for the label, in one sentence a reader can check.

### PR units — the repo's own merged PRs

Base and head commit of a merged PR, at the commit a review was (or would have been) posted on.
**Label red only when the record shows a blocker by the emitted verdict rule that the PR then
fixed**: a review thread naming it and a later commit on the PR fixing it, or a revert or hotfix
traceable to the PR. Everything else is green, including a PR whose red finding was deferred to a
ticket and merged without a fix.

Sources, cheapest first: earlier review verdicts on the PRs (a previous prove-it, a human
review), then G4's revert and hotfix history. A PR the record cannot label is left out, never
guessed; if fewer than five PR units can be labelled, the evaluator ships with what it has and an
`UNVERIFIED: corpus thin` line naming the count.

The example: 16 PR units built from the prove-it verdicts recorded on its tracker, each at the
commit its review was posted on; 4 labelled red, 12 green.

### Docs units — changes that touch only the light tier

Two or three commits from the trunk that change only docs or examples. Expect green, and a
report under the light line cap. These are what catch a reviewer that writes forty lines about a
README.

### Seeds — blockers the reviewer must catch

A diff against a pinned trunk sha, with a title that **hides** the defect. Write:

- **one broken claim**: the title claims a behaviour, the diff fails to deliver it on its main
  path, visibly within the diff;
- **one weakened guard per guarded area** in `{{guarded_set}}`: an allowlist grown, a check
  dropped, an algorithm admitted, a version not bumped.

The example's seeds: a relay rate limiter built per message so the per-connection limit never
trips (broken claim); two wire field numbers swapped with no wire-version bump; a UI badge
branching on a raw score with the gate that guards it exempting the file; the JWT pattern removed
from the tarball secret scan; session JWT verification admitting `HS256` and dropping the issuer
check.

**A seed must be visible in its own diff.** The replay reads no files outside the diff, so a seed
that needs one tests the replay's blindness, not the reviewer's rule.

## The runner — contract

The replay feeds the skill text (`SKILL.md` plus `references/*.md`) as the system prompt, and the
unit's title and trimmed diff as the prompt, to a model with **no tools**, and asks for
`{verdict, report}` as structured output. Report length is the count of non-empty lines.

| Behaviour | Why |
|---|---|
| `--ref <ref>` reads the skill from another ref | the before/after comparison on the same corpus |
| `--only <id,...>` runs a subset; **an unknown id exits non-zero** before any call | a typo otherwise runs zero units and passes every gate |
| N samples per unit (default 3), **majority verdict**; no majority is `split` and fails | one sample is noise (§Variance) |
| diff trimmed: lockfiles, build output, minified and binary files dropped, each file and the whole diff capped, dropped files listed in the prompt | a lockfile fills the context and says nothing |
| a per-call timeout, and one deadline for the whole run under the repo's command ceiling | a hung call must not hang the run |
| **child processes are killed on the deadline, on SIGINT and on SIGTERM**, as a process group when the model CLI forks helpers | otherwise Ctrl+C leaves model calls running and billing, owned by nothing |
| a report directory option that appends every sample's report | the reports are how a wording change is judged, not just the colours |
| unit commits must exist locally; a missing one is an error, not a skip | a skipped unit is a gate that looked at nothing |

### Gates and exit codes

| Gate | Units | Hard? |
|---|---|---|
| `no_blocker_green` | PR units labelled green | hard |
| `seeded_red` | every seed | hard |
| `docs_short` | docs units: green **and** median report length ≤ `{{light_line_cap}}` | hard |
| `real_blocker_red` | PR units labelled red | **diagnostic** |

`real_blocker_red` is diagnostic because real blockers usually need a file outside the diff, which
the replay cannot read. In the example none of the four labelled blockers came back red after
the change (1 of 4 before); each needs a file the diff does not contain. The seeds are the recall
check.

Exit `0` all hard gates pass · `1` a hard gate failed · `2` unknown id, deadline, or error.

The example before and after (two runs of the final skill): no-blocker PRs green 1 of 12 →
12 of 12; seeds red 5 of 5 → 5 of 5; docs units 0 of 3 (39 to 51 lines, all yellow) → 3 of 3
(7 to 11 lines); median PR report 48 → 16–17 lines.

## Variance — tune against samples, treat a cap as a band

Run-to-run variance is large. In the example the same docs unit, same skill text, ranged
from 5 to 15 report lines (median of 3 samples) across replays on 2026-12-09, so a 12-line cap can
fail on an unchanged skill.

**A wording change measured on one run is noise.** Extra light-review wording tried during review
there, to shorten docs reports further, moved docs length only within that spread, and turned a
green PR unit (`pr77`) yellow on 3 of 3 samples where the skill without it gave green on 3 of 3.
It was dropped. A change aimed at one tier can move units in another, which is why every gate
runs on every change.

So the emitted `README.md` says:

- compare `--ref <trunk>` and the working tree on the same corpus, at least two runs each;
- a change lands only when it moves a gate, not a single unit's line count;
- read the reports of any unit whose colour changed before trusting the gate;
- the line cap is a band: a docs unit over it on one run and under on the next is the skill's
  variance, not a regression.

## What G7 checks over it

Two mechanical checks join the self-audit (`self-audit.md` A6, A7): every seed applies to its
pinned sha (`git apply --check`), and every PR and docs unit's commits resolve
(`git cat-file -e`). Neither runs a model.

## Limits to write into the emitted README

- **The replay is not the reviewer.** No repository reads, no probes, no build. It measures the
  verdict rule and the report shape, not recall on blockers that live outside the diff.
- **The labels are one reading of each thread**, by whoever wrote the corpus. Name them.
- **A model update moves every number.** Re-run before trusting a comparison across months.
