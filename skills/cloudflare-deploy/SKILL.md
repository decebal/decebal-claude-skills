---
name: cloudflare-deploy
description: Take a web project (static site, SPA, Next.js, Rust/Dioxus, a server app) to production on Cloudflare Workers with Static Assets. Triage what can be static, what needs a Worker and what must stay on a server; onboard the zone and DNS one layer at a time; SSL Full (strict); a pinned wrangler.jsonc with run_worker_first scoped to /api/*; versions upload → preview → canary → rollback; cache correctness; storage choice (D1/KV/R2/Queues/Durable Objects); verified cost numbers. Every production action is prepared for a human to approve, never run. Use for "deploy to cloudflare", "move this site to cloudflare", "workers static assets", "wrangler.jsonc", "cf-cache-status", "cloudflare rollback", "cut our hosting bill", "fly to cloudflare".
---

# Cloudflare deploy

The target shape: public pages served as Workers Static Assets (asset requests
are free and unlimited), a Worker only on the paths that need code, and a
server elsewhere only for what Cloudflare cannot hold. No machine stays warm
that does not have to.

**You prepare; the human runs.** Every command that changes production
(`wrangler deploy`, `wrangler versions deploy`, `wrangler rollback`,
`wrangler secret put`, `wrangler r2 bucket create`, DNS records, nameservers,
SSL mode, plan purchases, `fly scale|deploy|machine`) is printed in full with
values filled in, beside its rollback, and waits for an explicit go. Read-only
commands run freely: `wrangler whoami`, `wrangler versions list`,
`wrangler deployments list`, `wrangler deploy --dry-run`,
`wrangler versions upload` (uploads a version, moves no traffic), `curl -sI`,
`dig`, `fly status`.

## The loop

1. **Triage** the project: [references/triage.md](references/triage.md). Write
   the table (path → static / Worker / server, with the reason) before touching
   config. Say plainly what does not move, and why.
2. **Config**: copy [templates/wrangler.jsonc](templates/wrangler.jsonc), fill
   it per [references/wrangler-config.md](references/wrangler-config.md). Gate:
   `npx wrangler deploy --dry-run --outdir <scratch>` exits 0.
3. **Zone, DNS, SSL**: [references/zone-dns-ssl.md](references/zone-dns-ssl.md).
   One layer per change, `curl -sI` between each.
4. **Ship safely**: [references/deploy-safety.md](references/deploy-safety.md).
   `versions upload` → preview URL check → human approves
   `versions deploy` at a canary split → 100% → rollback rehearsed.
5. **Cache and storage**: [references/cache-and-storage.md](references/cache-and-storage.md).
   `cf-cache-status` read on the custom domain for every route class;
   authenticated responses carry `Cache-Control: private, no-store`.
6. **Cost**: [references/cost.md](references/cost.md). Before and after per
   month, arithmetic shown, each number with its source URL and fetch date.
   Re-fetch the pricing pages before quoting a client.
7. **Receipt**: the evidence pack in [references/deploy-safety.md § Receipt](references/deploy-safety.md#receipt).

## Hard rules

- **SSL mode Full (strict).** Never Flexible: with an HTTPS-redirecting origin
  it loops (`ERR_TOO_MANY_REDIRECTS`) and the origin leg is plaintext.
- **`run_worker_first` is an array of dynamic paths** (`["/api/*"]`), never
  `true` and never a bare `"/*"`: either makes every static file a billed
  Worker invocation. On the Free plan, past 100,000 Worker requests a day,
  Cloudflare answers Error 1027 (fail closed) or, on a route set to fail open,
  bypasses the Worker. A telemetry Worker in front of HTML pages takes `"/*"`
  only with the framework's asset directory and every asset class negated,
  and must fail open:
  [references/deploy-safety.md § Telemetry Worker](references/deploy-safety.md#telemetry-worker-in-front-of-static-pages).
- **Moving a hostname that already serves traffic: a Worker Route, not a
  Custom Domain.** A Custom Domain needs the hostname free (no existing CNAME;
  Cloudflare creates the record). A route (`{ "pattern": "example.com/*",
  "zone_name": "example.com" }`) on the existing proxied record needs no DNS
  change: [references/zone-dns-ssl.md § 4](references/zone-dns-ssl.md#4-attach-the-worker).
- **Bindings are not inherited into `env.*`.** `vars`, `kv_namespaces`,
  `r2_buckets`, `queues`, `durable_objects`, `services`, secrets: repeat them in
  every environment block. Treat `d1_databases` the same.
- **Pass `--env` on every remote command** once `env` blocks exist. Each env
  is its own Worker script (`<name>-<env>`) with its own secrets: run
  `wrangler secret put <KEY> --env <env>` for each one. A secret set on the
  top-level Worker does not exist in `<name>-staging`.
- **`wrangler secret put` deploys to 100%** and overrides a canary split; during
  a gradual rollout use `wrangler versions secret put`.
- **A rollback reverts code, not data.** D1 rows, KV, R2 objects stay. Schema
  changes go expand-then-contract so the previous version still runs.
- **SPA fallback is `not_found_handling: "single-page-application"` plus a
  Worker on `/assets/*`**, never a `/* /index.html 200` rule in `_redirects`:
  at the edge `_redirects` runs before asset matching and served `index.html`
  for the JS bundle. SPA mode alone still answers a missing asset
  (`/assets/nope.js`) with 200 `text/html`; on a live deploy (2026-12-20) only
  [templates/spa-worker.ts](templates/spa-worker.ts) on
  `run_worker_first: ["/assets/*"]` turned that miss into a 404.
- **Verify a referenced asset, not just the page.** Curl the JS, wasm and CSS
  the page loads and check each `content-type`; prove on a real `workers.dev`
  preview, never `wrangler dev`, which applied `_redirects` differently.
- **Never cache personalised data publicly.** Verify with `curl -sI`, never by
  reading config.
- **Containers are not a server replacement for stateful workloads.** They need
  Workers Paid and their disk is ephemeral (2 GB default, up to 20 GB per
  instance; nothing persists across restarts); anything needing a
  durable disk (an event store, SQLite on a volume, a native binary with local
  state) stays on its server.

## Prior art to reuse

If the project is a rust-v2 bet, the template already has
`cargo xtask stage-cloudflare` / `prepare-cloudflare` / `receipt-cloudflare`
(see its `docs/DISCOVERY_RELEASE.md`); use those rather than hand-rolling the
asset staging.

## Sources

- Flavio Copes, *The Cloudflare Handbook*, https://flaviocopes.com/cloudflare/
  (page dated 2026-12-08, read 2026-12-19). Cited, not copied.
- Cloudflare developer docs, each page linked where its fact is used; all read
  2026-12-19.
- `wrangler` 4.131.2 `--help` output for exact CLI flags.
