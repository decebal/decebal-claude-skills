# Estimation — rock/sand/water, never time

Portable. No stack assumptions. Incident:
`~/.claude/rules-reference/estimation-incident.md`.

Never forecast in time units (hours, days, sprints, "an afternoon"): not in
replies, PRs, commits, prompts to a subagent, or a schema field you design. A
time estimate reads as a commitment nobody measured; 18 agents once filled an
`effortHours` field with invented numbers. Measurements of the past ("cold
clippy took 3m36s") are facts and stay welcome.

Classify by how well the work is understood, not its size, and name what would
move it up a tier:

| Tier | State | Next action |
|---|---|---|
| rock | shape known, unknowns named | bet it |
| sand | scope will move once started | shape it first |
| water | unmapped | spike it; the spike's output is a classification |

A tier is not a duration in disguise. Only rocks are bet on; there is no
backlog and no automatic rollover of a bet that did not land. When an external
form forces a duration field, fill it and put the tier and reason in the body.
In a schema you design, use `confidence: "rock" | "sand" | "water"`.
