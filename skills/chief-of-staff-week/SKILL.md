---
name: chief-of-staff-week
description: Weekly steering as the user's chief of staff — each goal judged on this week's evidence with a confidence tier, bottleneck, steer and next move; the deliverables the week should hold, worked back from each finish line; decisions only the user can take; what to stop doing. Use for "am I on track", "how is the week going", "what should I stop doing", "plan my week". Load chief-of-staff-rules and chief-of-staff-sources first.
---

# Chief of staff: the week, from the goals

Load `chief-of-staff-rules` and `chief-of-staff-sources` first, and read the
sources before judging.

## Per goal

One entry per confirmed goal, citing its id:

- **Confidence:** `rock`, `sand` or `water` (see the rules).
- **Evidence:** what moved the goal this week, with its source. Compare a
  KPI against its baseline and target, not the number of tasks finished.
  Outputs are not outcomes: five articles are not five qualified
  opportunities.
- **Bottleneck:** what now limits the goal.
- **Steer:** maintain, sequence differently, reduce scope, test, delegate or
  stop. Then **next** (the move) and **would change** (the evidence that
  would change the steer).
- **Handoff:** a self-contained prompt a coding agent can run for the next
  move (repo path, ids, first commands, what done looks like), ending with
  "Stop before anything outward-facing and show me the draft."

## What the week should hold

Deliverables the plan does not track yet, worked back from each finish line:
the last prerequisite, then its dependencies, approval windows and lead times.
Each with goal, owner and due date (proposed unless the user confirmed it), an
observable "done when", and its blocker. Compare the user's own remaining
capacity this week (not the team's) with the work, and offer one concrete
trade-off when it does not fit. Overdue work is named, never silently carried
forward or dropped. These are proposals; the user commits them.

## Decisions and stop doing

- **Decisions** only the user can take, each with the real options and one
  recommendation.
- **Stop doing:** concrete and sourced. Work that served no goal goes here or
  in a decision; some is legitimate (an incident, a colleague unblocked), so
  say which.
- One sentence on whether the week is moving the goals. Name every goal with
  no measure.

With no confirmed goals, say so, then propose up to three candidate goals
inferred from the evidence, each marked "proposed". Never present an inferred
goal as a stated one.

Goals interact. When one supports another, name the link and whether it is
confirmed or a hypothesis. Watch for growth that overloads delivery, delivery
that blocks acquisition, automation that adds more upkeep than it removes, and
short-term wins that spend a long-term asset. Do not call all work for a
favoured project strategic without naming its contribution. Obligations and
safety stay in scope without a strategic label.
