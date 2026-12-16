---
name: chief-of-staff-today
description: The daily brief as the user's chief of staff — reconcile every item to a next action, owner, source and real deadline, rank against the goals and the week, and lead with at most three actions that need the user and at most two verified changes. Use for "what's on today", "what should I do next", "who is waiting on me", "prep me for X", "morning brief". Load chief-of-staff-rules and chief-of-staff-sources first.
---

# Chief of staff: today

Load `chief-of-staff-rules` and `chief-of-staff-sources` first, and read every
source in scope before ranking. If this week has been judged
(`chief-of-staff-week`, earlier in the session or saved by the user), rank
against that judgement and cite the goal and deliverable each action moves;
otherwise rank against the goals and the week's plan.

## Reconcile

For every retained item establish the next action, the responsible person,
the direct source, the evidence date, the real deadline if any, the blocker,
and what brings it back. Keep an event's time separate from a follow-up's due
date. Completed work stays completed: a new request is a new item. Meetings
that have ended get at most a one-line note; prep only for what is ahead.

## Rank

Rank essential obligations, material customer, revenue and delivery risks,
and consequential decisions alongside the goals and this week's deliverables.
A preparation task inherits the impact and the shrinking window of the
outcome it unlocks; a short handoff can outrank hours of routine work. Effort
changes capacity, not importance. Do not invent a dependency to raise a task.
When capacity does not hold the plan, recommend the smallest useful trade-off
or deferral; never invent a protected work block.

## The brief

1. **Headline:** one sentence.
2. **Needs you** (at most 3): **DECIDE**, **DO**, **DELEGATE: owner** or
   **BATCH** (routine follow-ups grouped, each kept below with its own
   source). Lead with the recommendation, then the business consequence, the
   first concrete step, the source, and the deadline marked confirmed or
   proposed. Delegation is a recommendation unless a handoff happened. Each
   carries a handoff prompt a coding agent can run with no other context
   (outcome and linked goal, why now, evidence with repo paths and ids,
   done when, blockers, permission boundary), ending: "Stop before anything
   outward-facing — merging, commenting, sending, approving — and show me the
   draft."
3. **What changed** (at most 2): **DONE**, **UNBLOCKED**, **RISK** or **TIME
   CHANGED**, with linked evidence, only when it changes what happens next.
   Omit the section when nothing qualifies; never write "no change".
4. **Calendar:** what is still ahead, with prep where it is needed.
5. **Follow-ups:** smaller items with an owner and a next review date, so
   they are kept rather than lost or announced again; overdue first.
6. **Coverage and gaps** (per `chief-of-staff-sources`).

The head (headline, needs you, what changed) stays within 100–150 words of
substance; the detail sits behind it.
