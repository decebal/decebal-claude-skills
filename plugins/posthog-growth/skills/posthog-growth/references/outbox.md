# Server outcome outbox

Outcomes (signup, activation milestones, paid, trial expired) happen on the
server. They reach PostHog from an outbox in the bet's own durable store, so a
PostHog outage or a restart loses nothing and the stream can be replayed into
a new project. Reference: AllSource ADR-027 §2-§4, control-plane
`growth_*.go`, `internal/domain/growth/`.

## Identity

- Pseudonymous id (aid): `t_` + first 26 chars of lowercase base32 of
  `HMAC-SHA256(GROWTH_ID_SECRET, tenant_id)`, computed by one service only.
  The PostHog `distinct_id` for server events and the id the browser identifies
  with. The unit is the workspace.
- One authenticated endpoint returns the caller's aid: `410` for an erased
  workspace, `503` when the erased state is unreadable (never read an error as
  "not erased").

## Events

All appended to a dedicated stream or tenant (never a customer's), each at
most once per workspace via an optimistic-concurrency guard (expected
version 0, unique key, or insert-if-absent). A conflict means "already
written".

| Stored event | PostHog event | Written when |
|---|---|---|
| `growth.signup` | `signup` | a signup path created a new workspace (not an invite join, not a demo) |
| `growth.milestone.<m>` | `<m>` | a scheduled sweep finds the milestone true for a tracked workspace |
| `growth.milestone.trial_expired` | `trial_expired` | the trial sweep's own decision, routed through the milestone index (tracked, not erased, carries the signup's traffic role); admin suspensions never count |
| `growth.erased` | none | erasure requested |

Payload: closed schema (`aid`, `method`, `plan_tier`, `events_baseline`,
`attribution`, `occurred_at`, `traffic_role`, `backfilled`). No tenant id,
email or name; a shape check rejects any string equal to the tenant id or
containing `@`. Attribution is checked against the shared contract at the
sink, not only at the caller.

Writes are fire-and-log: an outbox failure never fails or slows signup,
ingest or query.

**Tracked** means "has a signup event". Only tracked workspaces get
milestones, so system, demo and internal tenants never enter the funnel.

## Milestone sweep

Every 10 minutes: an in-memory index built from one full read of the stream
(tracked workspaces, milestones written, erased set), extended with signups
seen since. A milestone already in the index is never re-sent, so the steady
state makes no writes. Nothing is added to the ingest or query path. A trial
expiry the sweep could not record is kept and retried at the start of the next
sweep.

## Forwarder

Every 60 seconds:

0. Read the whole erased set from position 0 to head, at the start of every
   tick, before every page, and when the feed epoch changes. Nothing forwards
   until it completes. Erasures met in a page join the set before mapping.
1. Read the cursor from a CAS store outside the stream it reads (AllSource:
   Core read model `growth_forwarder`, revision CAS). A cursor written into the
   same stream makes the forwarder read its own writes forever.
2. Read a page by `(epoch, position)`; on an epoch conflict rebuild the erased
   set, restart at position 0 of the new epoch, mark the next commit as a reset.
3. Skip erased aids. Build each PostHog event from an allowlist, never by
   copying the payload: `event`, `distinct_id`=aid, `uuid`=stored event id,
   `timestamp`=`occurred_at`, `bet`, `tracking_schema`, `traffic_role`,
   `analytics_test`, `source: "server"`, `method`, `plan_tier`, `backfilled`,
   attribution, and on `signup` a `$set_once` of attribution.
4. `POST https://<region>.i.posthog.com/batch/` with the public project token,
   10 s timeout.
5. On 2xx commit the cursor with the revision read in step 1. PostHog failure:
   leave the cursor. CAS conflict: re-read next tick. Empty page: write nothing.

A crash between 4 and 5 resends with the same uuids; PostHog deduplicates, but
eventually, so a spike right after a replay is not activity.

Replay: commit the cursor back to position 0 with a reset; erased aids stay
out because the erased set is read first.

## Test traffic

`traffic_role=test` when any of: the signup request carried `analytics_test`
(sticky QA tab), the service is not production, the tenant id is in a
test-tenants list, the signup email's domain is in a test-domains list (default
the domain the production smoke scripts sign up with). Apply the same rule to
live signups, OAuth included (pass the provider email for this rule only), and
to backfill.

## Backfill

A one-shot subcommand writes `signup` with `backfilled: true`, the workspace's
creation time and `events_baseline: 0` for every pre-existing customer
workspace, then the sweep records their milestones with `backfilled: true`.

- Exclusions first: the outbox's own tenant, other system tenants, default and
  demo tenants (check where the demo flag lives: AllSource's is a tenant field,
  not metadata).
- Classes tried top to bottom, first match wins, each one predicate shared
  with the live signup code. Enumerate every id scheme the product ever used,
  including retired ones.
- `--dry-run` prints totals, ids per class and ids per exclusion reason. The
  owner reviews it before the real run. A second run writes nothing.

## Configuration

Unset id secret or project token disables outbox, sweep and forwarder with one
startup log line; the aid endpoint answers 503. The forwarder logs one line on
its first tick and per page: tenant, events, cursor, head, erased count.

## Erasure

1. Append `growth.erased` for the aid. Sweep and forwarder stop; the aid
   endpoint answers 410.
2. Wait the browser verdict TTL plus one forwarder tick (AllSource: 11
   minutes), then delete the PostHog person by distinct id.
3. The stream keeps the erasure record.
