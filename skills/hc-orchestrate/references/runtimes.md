# Runtimes for hc-orchestrate lanes

What each harness gets and what stops it. The design and its reasons are in
`docs/adr/0001-hc-runtime-routing.md`; the data `hc-route` reads is
`scripts/runtimes.toml` and `scripts/sandbox/*.json`.

## claude

Orchestrator, conductor, reviewer, scout and investigator lanes, and any builder or tester lane
`hc-route` keeps on Claude. Started with the orchestrator's own `claude --permission-mode <mode>`
line; guarded by the `claude-guard` hooks in `~/.claude/settings.json`.

## pi (all providers)

Builder and tester lanes on rock work, started only by `hc-route launch`.

- **Clone.** `~/.local/state/hc-route/lanes/<id>/repo`, a `git clone --shared` of the worktree
  (`--no-local` for a private lane) with no remote and unsigned commits. Its commits reach the
  worktree only through `hc-route collect`, as a bundle fetched into `refs/hc-route/<id>`.
- **pi itself** runs with `env -i`, its own agent dir holding one provider's credentials,
  `--tools read,bash,edit,write -ne -na --no-mcp --offline -ns`, the `pi-guard` extension and the
  rules file appended to its system prompt.
- **pi-guard** sends every tool call and `!command` to `claude-guard pi-lane` and blocks on deny,
  timeout or error. It runs each allowed shell command under `srt` with the lane's
  `sandbox.json`: no network, writes only in the lane directory and the `cos` build lock, reads
  only from an allowlist.
- **Rules.** Remote providers read `~/.local/share/hc-route/pi-rules.md`, rendered by
  `hc-route install` from the `@` rules of `~/.claude/CLAUDE.md`. `ollama` reads the 4 KB
  `pi-rules-local.md`.
- **Readiness.** `hc-route doctor` shows each provider's state and the Build checks. No pi lane
  starts until every required Build check is recorded for the installed pi, `srt` and
  `claude-guard`.

| Provider | Order | Notes |
|---|---|---|
| `openai-codex` | first | ChatGPT plan; shares the Codex CLI limits |
| `xai` | second | Grok plan |
| `openrouter` | when both plans are limited | per token |
| `ollama` | only provider for `--private` lanes | local; readiness checks the model is listed, not that it loads |

## Not routed

Codex CLI lanes, `cos agents spawn`, and lanes started from hc templates.
