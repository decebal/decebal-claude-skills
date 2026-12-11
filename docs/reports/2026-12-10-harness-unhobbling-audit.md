# Harness unhobbling audit — 2026-12-10

An audit of the global Claude Code harness (`~/.claude/CLAUDE.md`, the
always-loaded rules, the `claude-guard` hooks and `hc-orchestrate`) against
Lance Martin's [Unhobbling agent harnesses](https://claude.dev/blog/unhobbling-agent-harnesses/)
(2026-12-08), and the changes made in response.

The post's claim: structure added to compensate for an older model's gaps now
costs tokens with no accuracy gain. Its benchmark measured, per planted
anti-pattern: a reviewer on every tool call +89% cost per ticket, mandatory
delegation to a specialist +55%, a re-check ritual +23%, a booster ("be extra
careful") +11%, none with an accuracy gain. Claude Code removed over 80% of its
own system prompt for the Opus 5 generation with no measurable loss on coding
evals. The author calls the numbers illustrative and says to measure your own.

## Findings and changes

| # | Finding | Post anti-pattern | Change |
|---|---|---|---|
| 1 | CLAUDE.md and `hc-orchestrate` required every delegation to start at least 2 sessions, 4 by default, never one child per item. This contradicted `agent-parallelism.md`'s own "under ~40 files, one agent". | Mandatory delegation, fixed roles | Delegation now says when it pays (`rules/agent-parallelism.md`, "When delegation is worthwhile"): one session per disjoint piece, up to 4, split by context. Work that fits one session stays in it |
| 2 | `comment-hygiene` ran on PostToolUse after every Edit/Write and fed back each added comment line, and CLAUDE.md restated the three tests that `rules/comments.md` already loads. | Reviewer on every tool call | Retired from the default install: `configs/settings.json` no longer registers it, and `rules/comments.md` carries the three tests as guidance. The subcommand remains as an opt-in Stop hook: once per turn it reads that turn's Edit/Write/MultiEdit calls from the transcript and reports their comment lines, and it stays silent on any other event. CLAUDE.md points at `rules/comments.md` |
| 3 | About 60 KB of rules loaded every session, heavy with incident narratives and bold/caps emphasis. | Fixed process guidance; boosters | `git-discipline`, `estimation`, `agent-parallelism`, `timeouts`, `process-ownership`, `evidence-discipline` and `anti-slop` trimmed to the rule plus a one-line reason. The narratives moved to `docs/rules-reference/` |
| 4 | `git-discipline.md` (10.9 KB) restated in prose what `pr-guard`, `stack-guard` and the pre-push gate enforce. | Redundant instructions | Rule text says what and why; the hook stays as the backstop |
| 5 | `bash-hygiene` blocked `&&`, `\|\|`, `;`, newlines, `$()` and backticks, so every chain cost extra round trips. `infra-guard` already splits chains and classifies every segment and every substitution body (`infra/shell.rs`). | Narrow tool as a ceiling | Chains and substitutions pass. `bash-hygiene` keeps the `\| tee`, `&>`, `2>&1` and scratch-path checks |
| 7 | `estimation.md` took 4.1 KB to say "no time estimates; classify rock/sand/water". | Over-weighted rule | 1.1 KB |
| 8 | Caps and bold emphasis across rules ("NEVER", "Ever.", "MUST"). | Boosters | Removed in the trimmed rules |

Always-loaded bytes for the 12 global rules plus CLAUDE.md and RTK.md went from
60,453 to 36,680.

## Kept, because the post endorses them

- `definition-of-done.md`: completion criteria checked on finished work.
- The 5-minute timeout: a visible hard limit as a backstop.
- `infra-guard`, `disk-guard`, `pr-guard`, `stack-guard`, `target-guard`:
  narrow tools that enforce a boundary.
- `ask-gate`: the owner's interface preference, not a model-capability patch.
- `claude-health-hook` / `claude-health-report`: the post recommends giving
  unattended runs a way to report harness problems.

## Not done, or not checked

- No before/after eval. The post says to compare score and cost; this change
  is unmeasured.
- `/doctor prompt-audit` and `/claude-api harness-audit` were not run.
- `rtk` failed a valid command in the audit session
  (`find … -not` → "rtk find does not support compound predicates"). A
  rewriting proxy should pass unsupported flags through; that is an `rtk`
  change outside this repo.
- `data-over-binary.md` and `testing-gates.md` were in context in a non-repo
  directory although CLAUDE.md says stack rules stay per-repo. What loads them
  was not traced.
- `ritual` and `ritual-full` skill bodies were not audited for fixed process.
- `skillsync hooks install` adds missing guards but never removes one, so an
  existing install keeps its `comment-hygiene` entry until it is deleted from
  `~/.claude/settings.json` by hand. A PostToolUse entry is already inert.
- Machine-local settings outside this repo: `~/.claude/settings.json` set
  `CLAUDE_CODE_SUBAGENT_MODEL=haiku`, which capped every in-process subagent at
  Haiku, and left `effortLevel` unset. Both were fixed on the machine directly.
- The five situational rules (`estimation`, `process-ownership`, `timeouts`,
  `agent-parallelism`, `debugging-discipline`) stay statically included.
  Moving them to `claude-rule-select` needs its coverage confirmed first; its
  source is not in this repo.
