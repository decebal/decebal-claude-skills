# Headless runs do not load skills — inline what they need

A `claude -p` run started by your own code (a scheduled brief, a CI reviewer, a
bot) usually passes `--disable-slash-commands` to keep the user's settings out.
**Under that flag no skill loads, by any route.** Neither does a `skills:` list
in the frontmatter of an agent passed with `--agent`: that preload applies to
subagents, not to the main thread.

| Setup | Skill loaded |
|---|---|
| `--agent` with `skills:` frontmatter, `--disable-slash-commands` | no |
| same, without `--disable-slash-commands`, no `Skill` tool | no |
| `Skill` tool allowed, slash commands on | yes |
| `Skill` tool allowed, `--disable-slash-commands` | no |

- **Put the instructions a headless run needs into its prompt**, assembled by
  the code that starts it (`include_str!` of the skill file, frontmatter
  stripped). The model does not choose whether to read a rule, so a safety rule
  cannot be skipped.
- **Give each run only its own instructions.** An agent file loaded whole by
  several runs, each then told "another run does that part", pays for the
  whole file every time and gets contradictory orders.
- **Never point a headless agent at a file it cannot read.** A run whose only
  tool is `ToolSearch` cannot open `references/*.md`; rules that live only
  there never reach it.
- **Check the run read what it was told to read**, from its tool-call log, not
  from its summary. Moving instructions from the system prompt into the user
  prompt changed one run's behaviour: it skipped two connected sources and
  reported them as not connected.

**Detail:** `~/.claude/rules-reference/headless-skills-canary.md`: the canary
that produced the table, and the incident.
