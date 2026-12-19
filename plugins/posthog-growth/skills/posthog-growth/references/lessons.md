# Lessons from AllSource

Every defect the AllSource design and code reviewers found (2026-12-18 to
2026-12-19: three design rounds, two amendment rounds, three code-review
rounds), one line each: what went wrong, what it cost, the check that
catches it. Run each check against the new bet.

## Browser

1. `before_send` scrubbed only `$current_url` / `$referrer`; persistent visitors also send `$initial_current_url`, `$session_entry_url`, `$initial_referrer` and `$set_once` URLs. Cost: a blocking design finding. Check: scrub every URL string at any depth (C5).
2. The scrub walked `properties.$set_once` but posthog-js puts `$set` / `$set_once` at the top level of the capture result. Cost: two design rounds. Check: test top-level and nested.
3. `/flags` sends persisted `$initial_person_info` outside `before_send`; a pending visitor triggered `/flags` through `setPersonPropertiesForFlags`. Cost: a new sink found during build, an ADR amendment. Check: scrub the persistence store (C6) and keep flags disabled until consent.
4. `disable_surveys: true` turns off `getActiveMatchingSurveys`, so the app-rendered survey never showed. Cost: blocking design finding. Check: `disable_surveys_automatic_display: true` only; the doctor forbids the other.
5. The denied mode was specified as "no storage" but `opt_out_capturing()` stores one opt-out key; only the pending mode was tested. Cost: should-fix finding. Check: e2e asserts exactly one `__ph_opt_in_out_` key.
6. Identify ran only from the dashboard layout, but new signups land on onboarding outside it, so the first session was never joined. Cost: should-fix. Check: mount identity on every route a new user reaches first.
7. A user switching workspace would identify a second id on an identified browser; PostHog refuses the merge. Cost: nit. Check: `reset()` before identify when the stored id differs, then opt back in.
8. Erasure covered the server only; the aid endpoint still served an erased id and the browser re-identified it, recreating the deleted person. Cost: should-fix, then the workspace verdict design. Check: 410 for erased, 503 when unknown, verdict resets on anything else.
9. Consent withdrawn while the verdict's session fetch was in flight released up to 50 held events under the workspace id and turned flags back on. Cost: blocking finding in code review round 2, on main. Check: re-read consent and identity after every await (C9); test deny mid-fetch.
10. The survey read consent once at mount; allowing analytics on the page showed nothing until reload. Cost: nit. Check: listen for the consent event.
11. Session replay needs the project-level recording switch even when code gates it. Cost: an owner-side setup step found late. Check: phase 2.
12. The project had console log capture and network timing on remotely. Cost: found only at ship. Check: phase 2 baseline, read back.
13. posthog-js drops headless traffic as bots; the e2e suite saw no events until `navigator.webdriver` and the user agent were overridden. Check: copy the fake's init script.

## Server

14. The forwarder read the `growth.` prefix, which matched its own cursor events: it read and wrote forever. Cost: blocking design finding. Check: cursor outside the stream it reads.
15. A `(timestamp, id)` cursor skips events that commit out of timestamp order. Cost: should-fix. Check: positional feed cursor.
16. After a feed epoch change the cursor commit carried no reset, and the store refuses a regressing checkpoint. Cost: blocking design finding. Check: reset exactly when the epoch differs; test a 409 restart.
17. The erased set filled from the pages being read, so a replay from position 0 resent erased aids before meeting their erasure. Cost: two blocking design findings. Check: read the whole erased set first (forwarder step 0).
18. `trial_expired` was written for every trial the sweep suspended, tracked or not, erased or not, always as production. Cost: blocking finding on main, code review round 1. Check: route every milestone through the tracked index and carry the signup's traffic role.
19. The trial predicate "suspended and window elapsed" matched admin and non-payment suspensions. Cost: should-fix. Check: only the trial sweep's own decision counts.
20. The sweep would re-append every true milestone every run, one 409 per tenant-milestone forever. Cost: should-fix. Check: in-memory index, zero writes in steady state.
21. Tenants created on paths the design did not list got milestones without a signup (orphan persons), and system, demo and outbox tenants entered the funnel. Cost: two should-fix findings. Check: tracked means "has a signup"; enumerate every tenant-creating path.
22. No source for `analytics_test` on server events; a fresh signup's id is unknown in advance. Cost: should-fix. Check: carry the flag in the signup request; test-domain rule.
23. OAuth signups skipped the test-email-domain rule (email not passed). Cost: nit. Check: apply the rule on every signup path.
24. A stale `oauth_attribution` cookie survived an authorize request with no attribution, even after consent was withdrawn. Cost: nit. Check: clear the cookie when the new request has none.
25. Signup carried browsing-derived attribution regardless of consent. Cost: should-fix. Check: campaign and AI-referral only with consent; self-reported source either way.
26. Browser and server allowlists were separate copies. Cost: should-fix. Check: one contract file, parity test on each side.
27. The AI-referral surface could not survive an allowlist built from a different vocabulary. Cost: blocking design finding. Check: a separate field whose enum is generated from the classifier's ids.
28. The attribution contract was checked one step before the sink, not at it. Cost: a nit carried through three review rounds. Check: validate inside the outbox writer.
29. Backfill rules missed legacy email-slug workspaces, anonymous trials, retired OAuth id schemes, and included production smoke tenants. Cost: five blocking amendment findings. Check: enumerate every id scheme ever used; test-domain rule; dry run reviewed by the owner.
30. The demo exclusion read `metadata.is_demo`; the flag is a tenant field. Cost: blocking amendment finding, twice. Check: read where the store actually keeps each field.
31. golangci-lint `errcheck` failed on unchecked type assertions in the backfill, and the lint job read green on main because a path filter skipped it. Cost: blocking finding, red gate hiding later regressions. Check: run the language's lint gate on the feature's files before push.

## Gates and process

32. None of the web growth tests or the Playwright suite ran in CI. Cost: should-fix, every browser sink ungated. Check: a dedicated CI job naming each file.
33. The runbook deleted the PostHog person before the forwarder could catch up. Cost: nit. Check: wait verdict TTL plus one tick; assert it in a test.
34. Two acceptance checks could not fail or failed when nothing was wrong (timing too tight, no fault injection). Cost: should-fix. Check: each acceptance check names what makes it fail.
35. A probe chased an ingestion lag that was query timing. Cost: two stray events in production. Check: query by `created_at`, wait.
