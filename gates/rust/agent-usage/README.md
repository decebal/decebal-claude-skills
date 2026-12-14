# agent-usage

Inputs to the monthly [compute cost exercise](../../../docs/reports/2026-12-15-compute-cost-exercise.md):
how many agent-hours ran, how many at once, and what a lane costs in CPU and
memory.

```sh
cargo install --path gates/rust/agent-usage
agent-usage usage --days 30                  # agent-hours and concurrency from session logs
agent-usage sample --out samples.jsonl       # append one CPU/RAM sample per live hc lane
agent-usage samples --in samples.jsonl       # p50 / p90 / max over the samples
```

`usage` reads `~/.claude/projects` and `~/.codex/sessions` (override with
`--claude` / `--codex`). A session runs from its first to its last
`timestamp`, capped at `--cap-hours` (default 8) so an idle tail does not count
as work. Subagent sessions add hours but not concurrency: they run inside their
parent's process. `--until YYYY-MM-DD` fixes the window for a repeatable run.

`sample` lists live `hc` terminals that run an agent, sums `ps` CPU % and RSS
over each one's process tree, and records the machine's cores and 1-minute
load. On macOS `ps` CPU % is a decaying average, so a sample reflects roughly
the last minute. Every external command runs under a 20 s deadline and is
reaped.

Sampling every 5 minutes for a week, as a launch agent:

```xml
<key>ProgramArguments</key>
<array>
  <string>/Users/you/.cargo/bin/agent-usage</string>
  <string>sample</string>
  <string>--out</string>
  <string>/Users/you/.local/state/agent-usage/samples.jsonl</string>
</array>
<key>EnvironmentVariables</key>
<dict><key>PATH</key><string>/Users/you/.local/bin:/usr/bin:/bin:/usr/sbin:/sbin</string></dict>
<key>StartInterval</key><integer>300</integer>
```

`PATH` must reach `hc`; launchd starts with a minimal one.
