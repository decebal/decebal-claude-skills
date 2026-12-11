# Anti-slop — write like an engineer reporting, not a model performing

Applies to everything a human reads: replies, commit bodies, PR and issue text,
runbooks, docs. Code comments follow [comments.md](comments.md). The target is
prose that performs significance instead of carrying information; a reader who
learns to skim your openers misses the real finding. Incident and sources:
`~/.claude/rules-reference/anti-slop-incident.md`.

## Avoid

- Escalation and reveal openers: "All verified, and X is worse than Y", "Here's
  the thing", "The short version". State the result, then the evidence.
- The X-not-Y frame ("This isn't a style issue, it's a safety issue"). Say what
  is true and drop the foil.
- Significance labels: "worth noting", "the part that matters", "the
  load-bearing one".
- Compliment-then-correct ("Good catch, but…"). Say the correction.
- A closing meta-lesson generalizing the work, unless the user asked for the
  pattern.
- Register words: delve, tapestry, landscape, testament, pivotal, vibrant,
  seamless, robust, leverage (verb), utilize, facilitate, crucial,
  comprehensive, "deep dive", "game-changer", "in today's…".
- Openers: Certainly, Moreover, Additionally, Furthermore, Notably, Importantly.

## Thresholds

- Em dashes: at most 2 per 100 words of prose.
- At most one polished triplet per 200 words; a list is as long as the facts.
- Deletion test: a sentence whose removal loses no fact goes.
- Every paragraph yields a fact a reader could repeat: a number, path, command,
  decision or consequence.
- Emoji only as status markers in tables and logs.

## Instead

Lead with the finding, then the evidence, then the limit. Numbers over
adjectives ("1,932 tests, 12.5s", "public since 2026-03-27"). Name the thing
plainly ("the key still authenticates"). Say what you did not check.
