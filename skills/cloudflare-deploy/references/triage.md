# Triage: static, Worker, or server

Decide per path, not per project. Most projects split three ways, and the split
is the whole cost story: static assets cost nothing per request, Worker
requests are metered, a server costs money while it is warm.

## The test per path

| Question | Yes → |
|---|---|
| Is the response the same for every visitor and known at build time? | **static asset** |
| Does it need per-request logic, auth, a form post, an API call, but no local disk and finishes inside the CPU limit (10 ms Free, 30 s default / 5 min max Paid)? | **Worker** |
| Does it need a durable local disk, a long-lived process, a native binary with local state, or a database engine you run yourself? | **server** (stays where it is, e.g. Fly) |
| Does it need WebSockets or strict per-entity ordering? | **Durable Object** (Worker side) |

Cloudflare Containers need Workers Paid and their docs describe instance disk
sizes and snapshots but no persistent disk
(https://developers.cloudflare.com/containers/platform/limits/). Do not move a
stateful store onto them.

## By project type

| Project | Static part | Worker part | Stays on a server |
|---|---|---|---|
| Static site (Hugo, Astro static, plain HTML) | everything | none (assets-only Worker, no `main`) | nothing |
| SPA (Vite, React, Dioxus web) | build output, `not_found_handling: "single-page-application"` | `/assets/*` (404 on a miss, `templates/spa-worker.ts`), plus `/api/*` if the app has a backend | the backend if it needs a disk |
| Next.js | `output: "export"` pages are plain static | SSR/route handlers need the OpenNext Cloudflare adapter; check the app's Node APIs against `nodejs_compat` before promising it | anything using a filesystem at runtime |
| Rust/Dioxus fullstack or Axum | prerendered/SSG HTML + wasm + assets | thin API Worker, or none | the Axum server if it holds state; scale it to zero when idle |
| Server app (Rails, Phoenix, Django) | public marketing pages, docs, assets | edge redirects, auth gate on static HTML | the app itself; Cloudflare in front as proxy/CDN only |

## Output of this step

Write a table into the project's deploy doc:

```markdown
| path pattern | class | why | cost driver |
|---|---|---|---|
| /, /pricing, /blog/* | static | same for everyone | none |
| /api/* | Worker | session check, D1 read | Worker requests + D1 rows read |
| api.example.com | server (Fly) | AllSource Core needs a volume | machine hours |
```

Then name what does not move and the plan for it (scale to zero, auto-stop,
leave as is). A server that answers only API calls behind a Worker can usually
run `min_machines_running = 0` with auto-start, at the price of a cold start on
the first request; measure that cold start and state it.

## Limits that change the answer

From https://developers.cloudflare.com/workers/platform/limits/ (read
2026-12-19):

- Files per Worker version: 20,000 Free, 100,000 Paid (Wrangler ≥ 4.34.0).
- Single asset: 25 MiB. Larger files go to R2.
- Worker bundle: 64 MiB, startup 1 s, memory 128 MB.
- Subrequests per request: 50 Free, 10,000 Paid.
- `_headers`: 100 rules; `_redirects`: 2,000 static + 100 dynamic.
