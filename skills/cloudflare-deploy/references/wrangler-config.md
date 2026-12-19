# wrangler.jsonc

Start from [../templates/wrangler.jsonc](../templates/wrangler.jsonc). Use
`wrangler.jsonc`, not TOML, for new projects: it takes the JSON schema and
comments.

## Field by field

| Field | Set it to | Why |
|---|---|---|
| `compatibility_date` | the date the project was last tested, pinned | runtime behaviour changes with the date; an unpinned or "today" date changes production under you |
| `main` | the Worker entry, or absent | an assets-only project has no Worker code and no request cost |
| `assets.directory` | the build output dir | add a `.assetsignore` (gitignore syntax) for files that must not ship |
| `assets.run_worker_first` | `["/api/*"]`, plus `"!/api/docs/*"` style negations | negative patterns win; order does not matter; max 100 entries |
| `assets.not_found_handling` | `"single-page-application"` (200 + `index.html` for every miss, asset paths included; pair it with [templates/spa-worker.ts](../templates/spa-worker.ts) on `"/assets/*"` so a missing bundle file is a 404; never replace it with a `_redirects` catch-all) or `"404-page"` (404 + nearest `404.html`) | without it a miss with no Worker is a bare 404; see [deploy-safety.md](deploy-safety.md#spa-fallback-not_found_handling-never-a-_redirects-catch-all) for the live-deploy evidence |
| `workers_dev` | `false` in production | otherwise the `*.workers.dev` hostname serves the same app, uncached and outside your WAF rules |
| `routes[]` | `{ "pattern": "example.com/*", "zone_name": "example.com" }` when the hostname already has a proxied record; `{ "pattern": "example.com", "custom_domain": true }` only when it is free | a route needs no DNS change; a custom domain needs an active zone in the same account, an exact hostname with no wildcard, and no existing CNAME on it (Cloudflare creates the record). See [zone-dns-ssl.md § 4](zone-dns-ssl.md#4-attach-the-worker) |
| `observability.enabled` | `true` | Workers Logs; lower `head_sampling_rate` on high traffic |
| `observability.logs.invocation_logs` | `false` when the Worker (telemetry, GEO or any logging path) promises to omit request data; default `true` | an invocation log is written per request with `$workers.event.request.url` (query string included), method, headers (which carry `cf-connecting-ip`) and `request.cf`; `console.log` lines still land, joined by `$metadata.requestId`. Keep `logs.enabled: true` |
| `vars` | non-secret config only | it is plain text in git; secrets go through `wrangler secret put` / `.dev.vars` (gitignored) |

Sources: https://developers.cloudflare.com/workers/static-assets/binding/ ,
https://developers.cloudflare.com/workers/configuration/routing/custom-domains/
(read 2026-12-19),
https://developers.cloudflare.com/workers/observability/logs/workers-logs/
(read 2026-12-20).

## Environments

`env.<name>` blocks inherit most top-level keys (`compatibility_date`,
`assets`, `routes`, `observability`, `limits`, `triggers`) but **not
bindings**. Non-inheritable per
https://developers.cloudflare.com/workers/wrangler/configuration/#non-inheritable-keys :
`define`, `vars`, `durable_objects`, `kv_namespaces`, `r2_buckets`,
`analytics`, `vectorize`, `services`, `queues`, `workflows`, `tail_consumers`,
`secrets`, and others. `d1_databases` is not in that list, but the prose says
bindings are not inherited: repeat it per env.

Symptom of a missing binding in `env.staging`: the generated `Env` type marks
it optional and `tsc` fails, or at runtime the binding is `undefined`.

An env deploys as a separate Worker script named `<name>-<env>`. Every remote
command takes `--env <name>`; forgetting it targets the top-level Worker.

Secrets belong to one script. `wrangler secret put <KEY> --env staging` sets it
on `<name>-staging` only; a secret set without `--env` exists on the top-level
Worker and is `undefined` in every env until it is put there too. List what
each script has with `wrangler secret list --env <name>`.

## Types

Run `npx wrangler types` after every binding change and commit the output; add
`npx wrangler types --check` to CI so config and types cannot drift.

## Gate

```bash
npx wrangler deploy --dry-run --outdir "$SCRATCH/cf-dry"          # top level
npx wrangler deploy --dry-run --outdir "$SCRATCH/cf-dry" --env staging
```

Both exit 0 before anything is uploaded. A dry run bundles and validates; it
does not check that bindings exist in the account.
