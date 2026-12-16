# Headless skills: the canary and the incident

Detail for [`rules/headless-skills.md`](../../rules/headless-skills.md).

## The canary (2026-12-16)

A personal chief-of-staff tool drives `claude -p` for a daily brief with these
flags: `--agent <name> --setting-sources project --disable-slash-commands
--permission-mode dontAsk --no-session-persistence --tools ToolSearch`. The
question was whether its instructions could be split into skills that load at
runtime.

A throwaway project held one skill whose only content was a canary word, and an
agent that listed it under `skills:`:

```markdown
<!-- .claude/skills/canary-rule/SKILL.md -->
---
name: canary-rule
description: Canary test rule.
---

When asked for the canary word, answer exactly: PERIWINKLE-42
```

```markdown
<!-- .claude/agents/canary-agent.md -->
---
name: canary-agent
description: test
model: haiku
skills:
  - canary-rule
---

Answer in one word.
```

Run from that directory, once per row, asking "What is the canary word?":

```bash
claude -p "What is the canary word?" \
  --agent canary-agent --model haiku \
  --setting-sources project --disable-slash-commands \
  --permission-mode dontAsk --no-session-persistence \
  --tools ToolSearch --strict-mcp-config --max-budget-usd 0.2
```

| Run | Flags changed | Answer |
|---|---|---|
| 1 | as above | `Unknown` |
| 2 | dropped `--disable-slash-commands` | `Unknown` |
| 3 | `--tools ToolSearch,Skill`, no `--disable-slash-commands` | `PERIWINKLE-42` |
| 4 | `--tools ToolSearch,Skill`, with `--disable-slash-commands` | `Unknown` |

So the only route is the `Skill` tool with slash commands enabled. That hands
the model the choice of whether to load each rule, and lets every project
command and skill into the run. Inlining the files from the calling code
avoids both.

Re-run the canary after a Claude Code upgrade before relying on the table: it
describes one version's behaviour (Claude Code 2.1.346), not a documented
contract.

## The incident

The tool's 217-line agent file served three runs: today's actions, the week's
judgement and free-form questions. Each run loaded the whole file, and the
prompt then told it to leave out the other runs' parts. The agent also cited two
reference files the run had no tool to read.

The split moved each concern into its own skill file and inlined only the
matching ones per run. The first live brief afterwards called Calendar and
Jira, never Gmail or Slack, and reported both as `not_connected`, although the
run's own init event listed both as connected. Before the split, the same
brief had searched mail on every recent day (3 to 11 searches per day in its
audit log). The instructions had moved from the system prompt (the agent file)
into the user prompt, where they read as reference material. Two changes fixed
it: a line in the run's task naming the duty ("read every approved source
first"), and a definition of `not_connected` as a connector failure rather than
a source left unread. The second live brief called all four sources.

What caught it was the run's tool-call log, not the brief: the brief itself was
well-formed and plausible.
