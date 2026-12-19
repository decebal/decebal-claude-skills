# Offer: production hosting on Cloudflare

**Status: draft.** Scope and prices are for the owner to set; nothing here is
a quote until they are filled in.

## What you get

Your public site served from Cloudflare's edge as static assets, which
Cloudflare does not charge for per request, with code running only on the
paths that need it, and a server kept only for the parts that need
one. Every change is reversible, and you get the evidence that it works.

## What we set up

1. **Triage.** A table of every route in your project: served as static files,
   handled by a Cloudflare Worker, or left on a server, each with the reason.
   We tell you plainly what does not move (for example a database that needs a
   persistent disk) and what we propose for it.
2. **Configuration.** A `wrangler.jsonc` in your repository with a pinned
   runtime date, static assets, Worker code limited to API paths, logging on,
   and separate staging and production environments.
3. **Domain and TLS.** Your domain onboarded to Cloudflare with existing DNS
   records checked line by line, web hostnames proxied, mail and SSH left
   direct, and TLS set to Full (strict).
4. **Safe deploys.** Upload, preview, canary, full rollout and rollback, with a
   rollback rehearsed in staging before the first production release.
5. **Cache correctness.** Long-lived caching for versioned assets, and
   `private, no-store` on every signed-in response so one customer's page is
   never served to another, checked on the live domain.
6. **Storage, if needed.** A recommendation among D1, KV, R2, Queues and
   Durable Objects for your data, with the limits that matter.
7. **CI.** A deploy pipeline using a least-privilege API token you create.
8. **Cost.** Your hosting cost per month before and after, with the
   arithmetic and the dated Cloudflare pricing pages it rests on.

## The checklist you receive

- [ ] Route triage table, and the plan for anything that stays on a server
- [ ] `wrangler.jsonc` validated by a dry run for every environment
- [ ] DNS records before and after, side by side
- [ ] TLS mode Full (strict) confirmed
- [ ] Preview URL checked before any traffic moved
- [ ] Canary and full rollout recorded, with version ids
- [ ] Rollback rehearsed, with its output
- [ ] `curl` header checks per route type on your live domain
- [ ] Signed-in responses shown as uncached
- [ ] Billing notification in place on your account
- [ ] Monthly cost before and after, sources dated

## What you keep doing yourself

- **Own the accounts.** The Cloudflare account, the domain registrar and any
  server host stay in your name and on your card. We work through access you
  grant and can revoke.
- **Approve production changes.** We prepare each change with its undo; you
  (or someone you name) approve it before it runs.
- **Registrar changes.** Switching nameservers happens at your registrar, by
  you or with you.
- **Billing.** Plan purchases (such as Workers Paid, if needed) and billing
  alerts are set on your account. Cloudflare documents billing notifications,
  not a hard spending cap.
- **API tokens.** You create the CI token from the permission list we give you.

## Out of scope

- Rewriting application code to remove a dependency on a server, beyond small
  changes needed to serve pages statically (priced separately if needed)
- Moving databases or stateful services that need a persistent disk onto
  Cloudflare
- Email hosting, registrar transfers, WAF rule tuning beyond defaults
- Ongoing operations after handover (available separately)

## Scope and price outline (owner to set)

| Package | Fits | Includes | Price |
|---|---|---|---|
| Static site | a site with no backend | triage, config, domain, TLS, deploy, receipt | _owner to set_ |
| Site + API | an SPA or Next.js app with API routes | the above + Worker routes, storage choice, CI | _owner to set_ |
| Hybrid | a product with a stateful server | the above + server scale-to-zero plan and edge in front | _owner to set_ |

Payment terms, timeline wording and any support period: _owner to set_.

## Evidence we hand over

- The receipt: dry-run output, version ids, deployments before and after,
  `curl -sI` results per route class, DNS before and after, TLS mode
- The rollback proof: the command, its output and a header check afterwards
- The cost sheet: before, after, arithmetic, and the Cloudflare pricing pages
  with the date we read them (re-read at the time of the quote)

Method: the `cloudflare-deploy` skill in this repository
([skills/cloudflare-deploy/SKILL.md](../../skills/cloudflare-deploy/SKILL.md)).
