# Zone, DNS, SSL

Every step here is a production change: prepare the exact action and its undo,
get the go, apply it, then check with `curl -sI` before the next one. Change
one layer at a time (DNS resolves → proxy on → Worker attached), so a failure
points at one change.

## 0. Record the current state first

```bash
dig +short NS example.com
dig +short A example.com; dig +short AAAA example.com; dig +short CNAME www.example.com
dig +short MX example.com; dig +short TXT example.com
curl -sI https://example.com | sed -n '1p;/^server:/Ip;/^location:/Ip'
```

Save the output in the deploy doc. It is the rollback for every DNS step.

## 1. Onboard the zone

The account owner adds the domain to their Cloudflare account. Cloudflare
imports existing records; **diff the import against step 0 line by line**
before nameservers change. MX, TXT (SPF, DKIM, DMARC, verification tokens) and
any SSH/mail hostname are the records most often missing or wrongly proxied.

Then the owner switches nameservers at the registrar. Rollback: restore the old
nameservers (propagation is governed by the parent zone's NS TTL, often 24–48 h:
say so before the switch).

## 2. Proxied vs DNS-only

| Record | Cloud | Why |
|---|---|---|
| web hostnames (apex, `www`, app) | orange (proxied) | gets TLS, cache, WAF; origin IP hidden |
| `mail`, MX targets, SSH, anything non-HTTP | grey (DNS only) | the proxy speaks HTTP/S only |
| a hostname served by a Worker custom domain | created by Cloudflare when the custom domain is attached | do not pre-create a conflicting CNAME |
| a hostname already proxied, moving to a Worker route | keep the existing proxied record | the route takes the traffic; the record stays as is |

A grey record publishes the origin IP. If the origin must stay private, lock it
to Cloudflare IP ranges or front it with Cloudflare Tunnel (two `cloudflared`
replicas).

## 3. SSL/TLS mode: Full (strict)

Full (strict) encrypts both legs and validates the origin certificate
(https://developers.cloudflare.com/ssl/origin-configuration/ssl-modes/full-strict/).
The origin needs a valid public cert or a free Cloudflare Origin CA cert.

Never Flexible: Cloudflare talks HTTP to the origin, the origin redirects to
HTTPS, and the browser shows `ERR_TOO_MANY_REDIRECTS`. Debug a loop with
`curl -sI` and read the `location:` header hop by hop.

A Worker custom domain has no origin leg; the mode matters for proxied records
that still reach a server.

## 4. Attach the Worker

Two ways, chosen by whether the hostname already has a record.

**Hostname already serves traffic (a migration off another host): Worker
Route.** Cloudflare will not create a Custom Domain on a hostname with an
existing CNAME record
(https://developers.cloudflare.com/workers/configuration/routing/custom-domains/),
and deleting the record first is an outage window. Keep the proxied record and
add a route:

```jsonc
"routes": [{ "pattern": "example.com/*", "zone_name": "example.com" }]
```

Requests matching the pattern go to the Worker; the record's old target stops
receiving them, so no DNS change is made. The record must stay proxied (orange):
a grey record never reaches the Worker. Rollback: remove the route and deploy,
or delete it in Workers Routes; traffic returns to the record's target. A
second hostname (`www` → apex redirect) gets its own small Worker with its own
route, e.g. `{ "pattern": "www.example.com/*", "zone_name": "example.com" }`.
Park the old host only after the checks below pass on the route.

**Hostname free (a new site): Custom Domain.**
`routes: [{ "pattern": "www.example.com", "custom_domain": true }]` in
`wrangler.jsonc`, applied by the approved deploy. Cloudflare creates the DNS
record and an Advanced Certificate. Removing the custom domain later does not
delete the certificate.

Check after each step:

```bash
curl -sI https://www.example.com | sed -n '1p;/^server:/Ip;/^cf-ray:/Ip;/^cf-cache-status:/Ip'
```

Expect `server: cloudflare` and a `cf-ray`. A `525`/`526` means the origin
cert does not satisfy Full (strict); fix the origin, do not downgrade the mode.
