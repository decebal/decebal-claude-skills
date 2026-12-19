# Deploy safety

A Worker deploy is two steps: upload an immutable **version**, then point a
**deployment** (a traffic split over up to two versions) at it. Uploading moves
no traffic, so it is safe to run; deploying and rolling back are the human's.

Flags below are from `wrangler` 4.131.2 `--help`; the flow from
https://developers.cloudflare.com/workers/configuration/versions-and-deployments/gradual-deployments/
and `.../rollbacks/` (read 2026-12-19).

## The flow

```bash
# 1. Upload (safe, no traffic). Note the version id it prints.
npx wrangler versions upload --env production \
  --tag "$(git rev-parse --short HEAD)" --message "<what changed>" --preview-alias pr-123

# 2. Check the preview URL it prints: the routes and headers from the receipt
#    below, and every asset the page references (§ Asset check).

# 3. Record what is live now: this is the rollback target only if it passes
#    the asset check on production. If it does not, the rollback is removing
#    the Worker route so the origin answers again.
npx wrangler deployments list --env production
npx wrangler versions list --env production
```

Prove a version on the preview URL or another real `workers.dev` deploy,
never on `wrangler dev`. In one production incident (2026-12) `wrangler dev`
matched assets before `_redirects`; the edge applies `_redirects` first, so a
rule that passed locally broke production.

## SPA fallback: `not_found_handling`, never a `_redirects` catch-all

An SPA sets `assets.not_found_handling: "single-page-application"`, which
serves `index.html` for any path with no asset. Never write
`/* /index.html 200` (or any wildcard rewrite with status 200) in
`_redirects`: in production `_redirects` runs before asset matching, so the
rule answered the real JS bundle with `index.html`. Every page returned 200,
the HTML looked right, and the app never booted.

SPA mode on its own does not 404 a missing asset either. Observed on a live
`workers.dev` deploy, 2026-12-20:

| Setup | `/assets/nope.js` | real JS / wasm / CSS | deep link |
|---|---|---|---|
| SPA mode, no Worker script | 200 `text/html` (with and without `Sec-Fetch-Mode: navigate`) | 200 | 200 HTML |
| SPA mode + Worker on `run_worker_first: ["/assets/*"]` returning 404 on a miss, no `_redirects` | 404 `no-store` | 200 `text/javascript`, `application/wasm`, `text/css` | 200 HTML |

A stale chunk URL after a deploy is exactly that miss: without the Worker the
browser gets HTML for a script. Use
[templates/spa-worker.ts](../templates/spa-worker.ts), add `"/assets/*"` (the
bundler's output prefix) to `run_worker_first`, and curl a missing asset on the
preview: it must be a 404. Requests under that prefix become Worker
invocations (Free plan: 100,000 a day).

## Asset check

A 200 on the page proves nothing about the app. On the preview URL before
deploy, and on the production hostname after, request what the page actually
loads:

```bash
curl -s https://app.example.com/ | grep -oE '(src|href)="[^"]+\.(js|mjs|wasm|css)"' | sort -u
curl -sI https://app.example.com/<referenced>.js    # javascript content-type
curl -sI https://app.example.com/<referenced>.wasm  # application/wasm
curl -sI https://app.example.com/<referenced>.css   # text/css
```

`content-type: text/html` on any of them means a rewrite is serving the shell
in place of the asset. Stop and roll back.

Then prepare for approval, each with its undo:

```bash
# canary: 10% to the new version, rest on the stable one
npx wrangler versions deploy <stable-id>@90% <new-id>@10% --env production \
  --message "canary <sha>" -y
# undo
npx wrangler versions deploy <stable-id>@100% --env production -y

# promote after the canary window shows no new errors in Workers Logs
npx wrangler versions deploy <new-id>@100% --env production -y

# rollback at any point (new deployment, 100% to the given version)
npx wrangler rollback <stable-id> --env production -m "<reason>" -y
```

What a rollback does not do: revert D1/KV/R2 data, resurrect a deleted
binding, or undo a Durable Object class migration (rollbacks across those are
blocked). Only the 100 most recent versions are rollback or deploy targets.

Secrets during a canary: `wrangler versions secret put` creates a new version
with the secret; plain `wrangler secret put` deploys at 100% and overwrites the
split.

Rehearse a rollback once in staging before the first production canary, and
record its output in the receipt.

## Telemetry Worker in front of static pages

Analytics or crawler telemetry on a static site needs a Worker on the HTML
paths. It must never be able to take the site down. The shape this batch
shipped (chargewindow, 2026-12):

```jsonc
"main": "worker/index.ts",
"assets": {
  "directory": "out",
  "binding": "ASSETS",
  // Next.js static export. HTML document paths only; every asset class is
  // negated, so images, scripts and fonts stay free asset requests that
  // never invoke the Worker.
  "run_worker_first": ["/*", "!/_next/*", "!/.well-known/*", "!/*.svg",
    "!/*.png", "!/*.jpg", "!/*.webp", "!/*.ico", "!/*.woff2", "!/*.txt",
    "!/*.xml", "!/*.json", "!/*.html"]
},
"routes": [{ "pattern": "example.com/*", "zone_name": "example.com" }]
```

That list is shaped for a Next.js export. For another framework, negate the
framework's own asset directory first (`!/_next/*` for Next.js, `!/assets/*`
for Dioxus and Vite), then the generic classes every build emits:
`!/*.js`, `!/*.css`, `!/*.wasm`, `!/*.map`, plus the image, font and text
types above. Copying the Next.js list to a Dioxus or Vite site sends every
script, stylesheet and wasm request through the Worker: billed invocations,
and on the Free plan asset traffic alone reaches the 100,000-request daily
limit.

How far `*` reaches is only partly documented. The
[static assets binding docs, `run_worker_first`](https://developers.cloudflare.com/workers/static-assets/binding/#run_worker_first)
(read 2026-12-20) say "The array supports glob patterns with `*` for deep
matching and negative patterns with `!` prefix" and "Negative patterns have
precedence over non-negative patterns", with only prefix examples
(`"/api/*", "!/api/docs/*"`). Whether a suffix pattern such as `!/*.svg`
matches a nested `/img/a.svg` is not stated: unverified. Prefer directory
negations (`!/assets/*`, `!/_next/*`, `!/img/*`), which match the documented
form, and confirm a suffix pattern on a preview URL by requesting a nested
file and checking the Worker did not run (no telemetry event, no invocation in
the Worker's metrics).

```ts
export default {
  async fetch(request: Request, env: Env, ctx: ExecutionContext) {
    // The page comes from static assets unchanged, whatever telemetry does.
    const response = env.ASSETS.fetch(request);
    try {
      const event = classify(request);
      if (event) {
        // Runs after the response is sent; a failure is logged, never thrown.
        ctx.waitUntil(send(event, env).catch(() => console.warn("telemetry failed")));
      }
    } catch {
      console.warn("telemetry classification failed");
    }
    return response;
  },
};
```

Three things make it fail open:

1. The asset fetch starts before any telemetry code and is returned whatever
   that code does.
2. Telemetry runs in `ctx.waitUntil`, after the response, with its own
   `.catch`; the synchronous part sits in `try`/`catch`.
3. On the Free plan, past 100,000 Worker requests a day, Cloudflare answers
   Error 1027 unless the route's request-limit failure mode is set to fail
   open (Workers Routes in the dashboard), which bypasses the Worker
   (https://developers.cloudflare.com/workers/platform/limits/). A bypass
   sends the request to the record's origin, so fail open serves pages only
   while that origin still serves them; once it is parked, a site expecting
   that volume needs Workers Paid. Not verified live: say so in the receipt.

`ctx.passThroughOnException()` forwards to the same origin on an uncaught
exception; with the `try`/`catch` and `.catch` above it never fires, and the
asset response is the fallback instead.

Keep the telemetry secret (e.g. an analytics key) a Worker secret per env,
never a `vars` entry.

## CI token

One API token per project, scoped to one account and the least it needs
(typically Account › Workers Scripts: Edit, plus D1/R2/KV Edit only if bound;
add Zone › Workers Routes: Edit only if routes are managed from CI). Never the
Global API Key. CI gets `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`; keep
the production token on the protected branch only, a separate one for staging.
The account owner creates the token; the skill writes down the exact
permission list.

## Spend guard

The account owner sets, in the dashboard:

- a billing notification (Manage Account › Notifications) for usage-based
  charges;
- on Workers Paid, a budget alert at a number they choose.

Cloudflare's docs read 2026-12-19 describe notifications, not a hard cap that
stops serving: say so to the client. The usual billing traps: unindexed D1
scans (billed per row read), KV write-heavy keys, R2 Class A operations,
Durable Object WebSockets that never hibernate, `run_worker_first: true`.

## Receipt

The evidence handed over after each production change, kept in the project's
deploy doc or PR:

1. Triage table and what stayed on a server.
2. `wrangler deploy --dry-run` output (exit 0) for each env.
3. Version id uploaded, preview URL, deployment before and after
   (`wrangler deployments list`).
4. `curl -sI` per route class on the custom domain: status, `server`,
   `cf-cache-status`, `cache-control`, run twice for static paths (second should
   be `HIT`).
5. The asset check: one referenced JS, wasm (if any) and CSS file per
   surface, each with its `content-type`, on the preview URL and on the
   production hostname. None may be `text/html`.
6. An authenticated request showing `cache-control: private, no-store` and
   `cf-cache-status` of `BYPASS` or `DYNAMIC`, never `HIT`.
7. DNS before/after (`dig` output) and the SSL mode.
8. The rollback rehearsal: command, output, and the asset check (item 5)
   after. The rollback target must be a version that passed the asset check;
   a target that never did can carry the same defect (one rollback landed on
   a version that also served `index.html` for its assets, and the fix was
   removing the route so the origin answered again).
9. Cost before and after per month, arithmetic shown, sources dated.
