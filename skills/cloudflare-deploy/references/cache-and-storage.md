# Cache correctness and storage choice

## Cache: verify on the wire

Read `cf-cache-status` on the **custom domain**. `*.workers.dev` and
`wrangler dev` do not exercise the edge cache, so a check there proves nothing.

```bash
for p in / /assets/app.<hash>.js /api/health /api/me; do
  echo "== $p"; curl -sI "https://www.example.com$p" | grep -iE '^(HTTP|cache-control|cf-cache-status|age):'
done
```

| `cf-cache-status` | Meaning |
|---|---|
| `HIT` | served from this data centre's cache |
| `MISS` | fetched, then stored |
| `EXPIRED` | TTL passed, refetched |
| `BYPASS` | skipped (e.g. `private`, cookies) |
| `DYNAMIC` | not eligible by default (HTML, JSON without a cache rule) |
| absent | the response did not pass the cache layer, common for Worker-generated responses; record it as observed, do not guess |

## Headers per response class

| Response | `Cache-Control` |
|---|---|
| hashed, immutable assets | `public, max-age=31536000, immutable` |
| mutable public file (`latest.json`) | `public, max-age=300` |
| public API, shared result | `public, s-maxage=60` |
| **anything behind auth or varying per user** | `private, no-store`, on every such response, including errors and redirects |

Set the authenticated header in code on the response itself, not only in a
Cache Rule: a later "cache everything" rule would otherwise store one user's
page and serve it to the next. Static asset headers go in `_headers` in the
assets directory (100 rules max).

Edge caching from a Worker (`caches.default`) is per data centre, needs
`ctx.waitUntil(cache.put(key, res.clone()))`, and is a no-op on `workers.dev`.

Auth-gated static HTML: add its path to `run_worker_first`, check the session
in the Worker, redirect when absent, else return `env.ASSETS.fetch(request)`
with `private, no-store`.

## Storage choice

Prices and limits from https://developers.cloudflare.com/workers/platform/pricing/
and https://developers.cloudflare.com/r2/pricing/ (read 2026-12-19).

| Store | Use for | Gotcha |
|---|---|---|
| **D1** (SQLite) | relational app data, ≤ 10 GB per database | billed per row read: an unindexed `WHERE` or `OFFSET` pagination bills every row scanned; check `EXPLAIN QUERY PLAN` for `SCAN`; bind values, never interpolate; migrations are append-only files; rollback does not undo them |
| **KV** | read-heavy config, flags, cached lookups | eventually consistent (around 60 s to propagate); about 1 write/s per key; never for counters, locks, one-time tokens or dedupe |
| **R2** | files, uploads, assets over 25 MiB, backups | zero egress, but Class A ops (put, list) cost $4.50/M; serve publicly via a custom domain, not `r2.dev`; stream bodies, do not buffer |
| **Queues** | async work, retries, fan-out | at-least-once delivery: consumers must be idempotent (dedupe in D1, not KV); set a `dead_letter_queue` or messages drop after `max_retries`; Free retention 24 h fixed |
| **Durable Objects** | WebSockets, per-entity serialisation, per-entity alarms | one object per user/room/tenant, never a single global id (it serialises everything); use the WebSocket Hibernation API or idle sockets bill duration; 10 GB SQLite per object |

None of these is a general server disk. A workload that needs one stays on its
server ([triage.md](triage.md)).
