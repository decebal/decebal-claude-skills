# Cost

Numbers below were read on 2026-12-19. **Re-fetch every source before quoting
a client**, put the fetch date beside each number, and show the arithmetic.

## Verified numbers

| Item | Price | Source |
|---|---|---|
| Static asset requests | "free and unlimited", no egress or bandwidth charge | https://developers.cloudflare.com/workers/platform/pricing/ |
| Workers Free | 100,000 requests/day, 10 ms CPU per invocation | same |
| Workers Paid | $5/month minimum **per account** (not per Worker): 10M requests + 30M CPU ms included; then $0.30/M requests, $0.02/M CPU ms | same |
| Files per version | 20,000 Free, 100,000 Paid; 25 MiB per file | https://developers.cloudflare.com/workers/platform/limits/ |
| D1 Free | 5M rows read/day, 100k rows written/day, 5 GB | https://developers.cloudflare.com/d1/platform/pricing/ |
| D1 Paid | 25B rows read/month, 50M written included; then $0.001/M read, $1.00/M written; $0.75/GB-month over 5 GB | same |
| KV Free | 100k reads/day, 1k writes/day, 1 GB | https://developers.cloudflare.com/workers/platform/pricing/ |
| Queues Free | 10,000 operations/day | same |
| R2 storage | $0.015/GB-month for existing subscriptions; **$0.0185/GB-month for subscriptions started on or after 2027-01-01** (existing ones move on 2027-03-15) | https://developers.cloudflare.com/r2/pricing/ |
| R2 ops / egress | Class A $4.50/M, Class B $0.36/M, egress free; free tier 10 GB-month, 1M A, 10M B per month | same |
| Containers | Workers Paid only; ephemeral disk only (2 GB default, up to 20 GB per instance), nothing persists across restarts | https://developers.cloudflare.com/containers/platform/limits/ |

## Worked shape (fill with the client's numbers)

```
before = Σ hosting line items per month (from the invoice, not a calculator)
after  = $0                                   static assets
       + $5 if Workers Paid is needed         (once per account, shared by all projects)
       + metered overage above included units (show units × rate)
       + whatever stays on a server           (its own invoice line, after scale-to-zero)
saving = before − after
```

Read the live state before writing the "before" column, never an older cost
model. A portfolio model dated 2026-09-10 put three Fly apps at $10.08/month
each for an API and a core machine at `min_machines_running = 1`. A live read
on 2026-12-19 (`fly machines list --json` per app) found all 12 of their
machines already at min 0, stopped or suspended: that saving had already been
taken, and quoting it again would have promised money already saved.
Static pages moving to Workers Static Assets remove the web tier's cost; the
machines that hold state stay and are sized or auto-stopped on their own
merits.

## What to say about money

- Free plan is enough for an assets-only site at any traffic.
- Workers Paid becomes necessary for Containers, more than 20,000 files, CPU
  over 10 ms, or more than 100,000 Worker requests a day (asset requests do not
  count).
- No hard spend cap is documented; billing notifications are. Say that.
- Prices change (R2 does on 2027-01-01). A quote cites the page and the date.
