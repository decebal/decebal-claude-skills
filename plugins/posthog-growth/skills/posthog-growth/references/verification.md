# Verification

Record each result with the date in the bet's analytics runbook. A check
that "passed" because it returned nothing has not passed; confirm the query
can see data first.

## Ingestion-lag trap

PostHog makes events queryable minutes after it accepts them. AllSource sent
two probe events chasing a lag that was query timing. Query by
`created_at` (ingestion time) rather than `timestamp` for fresh events, and
wait several minutes before concluding anything is missing. Backfilled events
carry old `timestamp`s and will not show in a "last hour" window by timestamp.

## HogQL (through the `posthog` MCP server)

```sql
-- server events arrived, by kind and role
SELECT event, properties.traffic_role AS role, count()
FROM events
WHERE properties.source = 'server' AND created_at > now() - INTERVAL 1 DAY
GROUP BY event, role

-- every server distinct id is a pseudonymous id
SELECT count() FROM events
WHERE properties.source = 'server' AND NOT match(distinct_id, '^t_[a-z2-7]{26}$')
-- want 0

-- no identifier leaked into properties
SELECT count() FROM events
WHERE properties.source = 'server'
  AND (properties.tenant_id IS NOT NULL OR properties.email IS NOT NULL OR properties.name IS NOT NULL)
-- want 0

-- no query strings in URL properties
SELECT count() FROM events
WHERE created_at > now() - INTERVAL 1 DAY
  AND (properties.$current_url LIKE '%?%' OR properties.$initial_current_url LIKE '%?%'
       OR properties.$session_entry_url LIKE '%?%' OR properties.$referrer LIKE '%?%')
-- want 0

-- every event carries the bet's contract properties
SELECT count() FROM events
WHERE created_at > now() - INTERVAL 1 DAY
  AND (properties.bet IS NULL OR properties.traffic_role IS NULL)
-- want 0 (exceptions sent outside posthog-js aside)
```

AllSource after rollout: `signup` 23, `traffic_role=test` 8, `backfilled` 23,
aid pattern 23, tenant id / email / name 0.

## Production browser checks

Open the canonical host with `?analytics_test=1` in a clean profile.

1. Before choosing: no `ph_` cookie, no PostHog localStorage key, no `/flags`
   request, cookieless `/e/` captures, the banner names PostHog.
2. Decline: exactly one `__ph_opt_in_out_<token>` key.
3. Allow: PostHog persistence keys appear, one `/flags` request, zero `/logs`
   or conversations requests; `posthog.get_distinct_id()` is the same after a
   reload.
4. No CSP error for the ingestion and assets hosts, including the recorder on
   a replay route.
5. Sign up from the QA tab: one outbox signup, one PostHog `signup` under
   `t_...` with `traffic_role=test`; the first milestone follows within the
   sweep cadence (AllSource: about 20 minutes).
6. After a quiet minute the forwarder cursor equals the feed head.
7. Open one recorded onboarding session and look for any key, tenant id or
   email; there must be none.
8. Restore the owner's own browser consent if a check changed it.

## Doctor

```bash
cargo run --quiet --locked --manifest-path <skill>/scripts/Cargo.toml -- check --repo .
```

Exit 0 with no `FAIL` lines. `SKIP` lines are setup gaps to name in the
report, not passes.
