# bot-precheck

An [Orca](https://orca.dev) automation precheck that lets a scheduled bot run only when
something changed, so a model is called for news and not for every tick. Used by the
bots in the [Orca bot experiments](../../../docs/plans/2026-12-18-orca-bot-experiments.md).

```sh
cargo install --path gates/rust/bot-precheck
bot-precheck <name> [--timeout <secs>] [--settle <secs>] [--tries <n>] -- <command> [args...]
bot-precheck ack <name>
```

It runs the command and compares its stdout with the output the last bot run
acknowledged, saved under `$XDG_STATE_HOME/bot-precheck/<name>` (default
`~/.local/state/bot-precheck/`).

| Exit | Meaning | Orca does |
|---|---|---|
| 0 | Output is non-empty, differs from the acknowledged one, has stayed the same for `--settle` seconds (default 0) and has been let through fewer than `--tries` times (default 3); saved as `<name>.out` | runs the bot |
| 1 | Unchanged, only whitespace, still settling, or given up after `--tries` runs without an ack | records `skipped_precheck` |
| 2 | The command failed or passed its deadline (default 45 s); nothing saved | records `skipped_precheck`, retries next tick |

A change stays pending in `<name>.pending` until the bot ends its run with
`bot-precheck ack <name>`. A run that fails, for example on a provider's rate
limit, is therefore retried on the next check instead of the change being lost,
and `--tries` bounds how often. `--settle` keeps a state that flips back and forth
between checks from starting a run.

The command runs as its own process group, so a `sh -c` pipeline that passes the
deadline is killed whole. An empty output never overwrites the saved state, so a
state command should print nothing when there is nothing to report.

As an Orca precheck:

```sh
orca automations create --name "Dispatcher" --bot Operator --trigger "*/15 8-23 * * *" \
  --precheck "bot-precheck dispatcher -- ~/.orca/bots/operator/bin/dispatcher-state" \
  --prompt "Read memory/dispatcher.md first and follow it exactly."
```

The bot then reads `~/.local/state/bot-precheck/dispatcher.out` to see what changed
and ends with `bot-precheck ack dispatcher`.
A manual `orca automations run` skips the precheck, so seed the state first by
running the precheck command by hand.
