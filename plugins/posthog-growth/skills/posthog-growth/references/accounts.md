# Accounts and MCP routing

The registry is data: [accounts.json](accounts.json), loaded by the doctor.
Add an account there, not in code.

| Account | Region | MCP URL | API host | Ingestion host | Key variable | Project | Repos |
|---|---|---|---|---|---|---|---|
| `allsource-eu` (default) | EU | `https://mcp-eu.posthog.com/mcp` | `https://eu.posthog.com` | `https://eu.i.posthog.com` | `POSTHOG_API_KEY` | 405546 "AllSource Production" | every repo not listed below |
| `longhand-us` | US | `https://mcp.posthog.com/mcp` | `https://us.posthog.com` | `https://us.i.posthog.com` | `POSTHOG_MCP_TOKEN` | not recorded yet | `technical-leaders/longhand` |

Keys are PostHog personal API keys, scoped to the account's organization,
exported in the shell profile or a secret manager, never written into a repo
file. The project token (`phc_...`) that the browser and the server forwarder
use is public and write-only; it is a different credential.

## Global default (already registered on the owner's machine)

Claude Code, user scope:

```bash
claude mcp add --scope user --transport http posthog https://mcp-eu.posthog.com/mcp \
  --header 'Authorization: Bearer ${POSTHOG_API_KEY}'
```

Codex, `~/.codex/config.toml`:

```toml
[mcp_servers.posthog]
url = "https://mcp-eu.posthog.com/mcp"
bearer_token_env_var = "POSTHOG_API_KEY"
```

## Repo override for a separate account

A repo-level server with the same name wins: Claude Code prefers a project
`.mcp.json` over user scope; Codex loads `.codex/config.toml` of a trusted
project, MCP servers included. Commit the example form and keep the key in the
environment:

`.mcp.json`

```json
{
  "mcpServers": {
    "posthog": {
      "type": "http",
      "url": "https://mcp.posthog.com/mcp",
      "headers": { "Authorization": "Bearer ${POSTHOG_MCP_TOKEN}" }
    }
  }
}
```

`.codex/config.toml`

```toml
[mcp_servers.posthog]
url = "https://mcp.posthog.com/mcp"
bearer_token_env_var = "POSTHOG_MCP_TOKEN"
```

A stdio proxy (`bunx mcp-remote <url> --header Authorization:Bearer ...`)
also routes, and the doctor reads its URL from the args. Its header must be
`${POSTHOG_MCP_TOKEN}` too: on 2026-12-19 a Longhand checkout's local,
never-committed `.mcp.json` held a literal key in that position, and the
doctor flags that form. Prefer the `http` form above; it needs no proxy.

Claude Code asks once to approve a project `.mcp.json` server; Codex needs the
project trusted. Until both are done, the global EU server answers instead,
which reads as "connected" against the wrong account.

## Verify

```bash
claude mcp get posthog   # read only the URL line and the ${VAR} name
codex mcp get posthog    # read only url and bearer_token_env_var
```

or `doctor check --only routing`. A `Failed to connect` with HTTP 401 means
the variable is unset in the shell that started the CLI, or the key belongs to
another region or organization; check `[ -n "$POSTHOG_API_KEY" ]`, never the
value. When the header is set, Claude Code does not fall back to OAuth.
