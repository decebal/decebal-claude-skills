# Interview — at most six questions

Ask none the census answered. Each question names the census evidence it rests on, so the
author answers the real question and not a guess at it.

| # | Ask when | Question | Default if unanswered |
|---|---|---|---|
| 1 | always | "These labels are in use: <tally>. Which are the collection a new ticket should be labelled from, and which are history?" | propose none; every label is `UNVERIFIED` |
| 2 | case duplicates or field-owned labels found | "`<a>` and `<b>` both exist, and `<release label>` duplicates the fix version. Which form is canonical, and are the others retired?" | prefer the field over a label; flag the duplicates, rename nothing |
| 3 | more than one summary shape per type | "Bugs read as `<shape A>` and `<shape B>`. Which should a new one follow?" | emit both shapes as observed |
| 4 | epics exist and parenting is mixed | "When does work get its own epic rather than a ticket under an existing one?" | propose a parent when one fits; never force one |
| 5 | a planning surface was found | "Which fields does the team write on `<surface>`, and which belong to someone else?" | no mirror job; the surface is named as read-only |
| 6 | statuses exist that no issue occupies, or a status name is ambiguous | "`<status>` is in the workflow but unused. Does the team move tickets through it?" | the status-upkeep table omits it |

Who a ticket is assigned to, and who may move it, needs no question: the emitted skill moves only
tickets assigned to the current user, everywhere.
