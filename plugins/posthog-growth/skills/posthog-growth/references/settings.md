# Project settings baseline

The client turns these channels off in code; the project must not turn them
back on remotely, because posthog-js sends them with the distinct id outside
`before_send`, where scrubbing and the workspace verdict cannot reach.

| Field (project API) | Value | Why |
|---|---|---|
| `session_recording_opt_in` | `true` | the project switch must be on for code-started replay to upload; the client decides which sessions record |
| `capture_console_log_opt_in` | `false` | console output in recordings; AllSource's project had it `true` until set up |
| `capture_performance_opt_in` | `false` | network timing in recordings carries request URLs |
| `autocapture_web_vitals_opt_in` | `true` | web vitals are the page signal every visitor sends cookieless |
| `logs_settings` | `null` (logs product off) | remote console-log capture |
| `conversations_enabled` | `null` or `false` | conversations widget sends the distinct id |

## Apply

Prefer the `posthog` MCP server (it acts on the account phase 0 routed to).
Without it, use the API with the key from the environment, never on the
command line in a form that echoes it:

```
PATCH <api_host>/api/projects/<project id>/
Authorization: Bearer <key from the account's variable>
{"session_recording_opt_in": true, "capture_console_log_opt_in": false,
 "capture_performance_opt_in": false, "autocapture_web_vitals_opt_in": true}
```

Change `logs_settings` and conversations only through the PostHog UI or MCP
tool that owns them; record the before and after values.

## Verify

Read the project back (MCP or `GET /api/projects/<id>/`) and run:

```bash
cargo run --quiet --locked --manifest-path <skill>/scripts/Cargo.toml -- \
  check --repo . --only settings [--project-id <id>]
```

A field absent from the response fails the check rather than passing it; if
PostHog renames a field, update `SETTINGS_BASELINE` in the doctor from the
API response, with a test.

Record the values read back, with the date, in the bet's analytics runbook
("Production setup"), as AllSource's `docs/runbooks/POSTHOG_ANALYTICS.md` does.
