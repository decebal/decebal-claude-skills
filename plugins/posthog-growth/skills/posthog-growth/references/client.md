# Consent-gated client

Reference implementation: AllSource `apps/web/src/lib/product-analytics.ts`
(posthog-js 1.434.2). The rules below are stack-neutral; the snippets are
TypeScript because posthog-js is the client. Adapt names (`<bet>`, storage
keys, routes) and keep every invariant.

## Invariants

| # | Invariant | Why it exists |
|---|---|---|
| C1 | One consent store (`granted` / `denied` / none) governs every analytics tool, kept in localStorage, broadcast with one window event | two stores drift; a cookie would itself need consent |
| C2 | No choice yet: cookieless capture, no cookie, no localStorage, no `/flags`, no survey, no replay | the pre-consent contract |
| C3 | Denied: same as pending plus `opt_out_capturing()`, which stores exactly one `__ph_opt_in_out_<token>` key | the refusal must be remembered; test that it is the only key |
| C4 | Granted: `opt_in_capturing()` turns persistence on in the same page load, no reload; flags enabled and reloaded | verified against 1.434.2 by the e2e suite (id survives reload) |
| C5 | `before_send` scrubs every absolute http(s) URL string to `origin + pathname` in `properties`, the top-level `$set` and `$set_once`, and nested `properties.$set`/`$set_once`, in both modes, at any depth | persistent visitors carry `$initial_current_url`, `$session_entry_url`, `$set_once` URLs with tokens |
| C6 | The posthog-js persistence store is scrubbed in place, every key at any depth, in `before_send`, on consent grant and after `identify` and `reset` | `/flags` sends persisted properties without passing `before_send` |
| C7 | Identify only with consent, only with the server-computed pseudonymous id (`t_` + 26 base32 of an HMAC of the tenant id); a different stored identity calls `reset()` first, then opt back in (reset clears consent) | raw ids embed emails; PostHog refuses merging two identified ids |
| C8 | Workspace verdict: a browser identified as a workspace sends under it only while this page load holds a confirmation (at most 10 min old) from the live session that the id is still the session's. Until then `before_send` holds events (cap 50, replay snapshots dropped) and flags stay off | stops a browser recreating a person the owner erased |
| C9 | After the session answers, consent and the current identity are re-read; if either changed, the held events are dropped and nothing is confirmed. Anything but the same id calls `reset()` | round-2 blocking defect: a deny mid-fetch released 50 events and turned flags on |
| C10 | Flags: disabled in config until consent and a fresh verdict; switched off again when the verdict lapses; background refresh off (`remote_config_refresh_interval_ms: 0`) | posthog-js reloads flags on any `$set` |
| C11 | Conversations and console-log capture off locally, and the project settings keep them off remotely | both send the distinct id outside `before_send` |
| C12 | `reset()` also empties posthog-js retry and request queues | queued requests resend under the old id |
| C13 | Experiments: a closed set of flag keys and variants; without consent, before flags load, or for an undeclared variant, the visitor sees `control` | |
| C14 | Survey: app-rendered, consent only, `single_choice` / `multiple_choice` / `rating` only; each answer must be one of the configured choices or an integer on the scale; verify the workspace before capture | built-in popover renders open text |
| C15 | Replay: consent only, named routes only, start on entering and stop on leaving or withdrawal; constant mask config; every element showing a key, tenant id, curl command or email carries `ph-no-capture` | |
| C16 | Every event carries `bet`, `tracking_schema`, `traffic_role` (`production` only on canonical hosts) and `analytics_test` (sticky per tab via `?analytics_test=1`) | every insight filters on them |
| C17 | Attribution: allowlisted campaign and AI-referral enums from one contract file shared by browser and server, kept per tab in sessionStorage; sent to signup only with consent; self-reported discovery source either way | values outside the contract are dropped, never an error |

## Init options

The doctor checks these on the `posthog.init(` call:

```ts
posthog.init(key, {
  api_host: apiHost,                     // the account's ingestion host
  autocapture: false,
  capture_exceptions: false,
  capture_pageview: false,               // pageviews sent per route by the app
  capture_pageleave: true,
  capture_performance: { web_vitals: true, web_vitals_attribution: false },
  cookieless_mode: "on_reject",
  opt_out_capturing_by_default: true,
  person_profiles: "identified_only",
  advanced_disable_feature_flags: true,
  advanced_disable_feature_flags_on_first_load: true,
  disable_session_recording: true,
  disable_surveys_automatic_display: true,  // never `disable_surveys: true`
  mask_personal_data_properties: true,
  disable_conversations: true,
  remote_config_refresh_interval_ms: 0,
  logs: { captureConsoleLogs: false },
  before_send: beforeSend,
  ...REPLAY_RECORDING_CONFIG,
});
```

```ts
export const REPLAY_RECORDING_CONFIG = Object.freeze({
  session_recording: Object.freeze({
    maskAllInputs: true,
    maskTextSelector: "[data-ph-mask]",
    blockSelector: ".ph-no-capture",
    recordHeaders: false,
    recordBody: false,
  }),
  enable_recording_console_log: false,
});
```

## Consent handler

```ts
export function applyAnalyticsConsent(posthog: PostHog, consent: Consent | null): void {
  const unconfirmed = consent === "granted" && unconfirmedWorkspace(posthog) !== null;
  posthog.set_config({ advanced_disable_feature_flags: consent !== "granted" || unconfirmed });
  if (consent === "granted") {
    if (posthog.get_explicit_consent_status() !== "granted") posthog.opt_in_capturing();
    scrubPersistedUrls(posthog);
    if (unconfirmed) void verifyWorkspace();
    else posthog.reloadFeatureFlags();
  } else if (consent === "denied") {
    if (posthog.get_explicit_consent_status() !== "denied") posthog.opt_out_capturing();
    dropHeldEvents();
  } else {
    if (posthog.get_explicit_consent_status() !== "pending") posthog.clear_opt_in_out_capturing();
    dropHeldEvents();
  }
}
```

Call it once after init with the stored choice, and from the consent event
listener together with the replay sync.

## Scrubbing

```ts
const SCRUB_DEPTH = 32; // bounded only so a pathological value cannot exhaust the stack

function scrubValue(value: unknown, depth: number): unknown {
  if (typeof value === "string") {
    if (!/^https?:\/\//i.test(value)) return value;
    try { const u = new URL(value); return `${u.origin}${u.pathname}`; } catch { return value; }
  }
  if (depth <= 0 || value === null || typeof value !== "object") return value;
  if (Array.isArray(value)) return value.map((item) => scrubValue(item, depth - 1));
  const record = value as Record<string, unknown>;
  for (const key of Object.keys(record)) record[key] = scrubValue(record[key], depth - 1);
  return record;
}

export function scrubUrls<T extends { properties?: object | null; $set?: object | null; $set_once?: object | null }>(event: T): T {
  for (const key of ["properties", "$set", "$set_once"] as const) {
    const value = event[key];
    if (value && typeof value === "object") scrubValue(value, SCRUB_DEPTH);
  }
  return event;
}

function scrubPersistedUrls(posthog: PostHog | null | undefined): void {
  const persistence = posthog?.persistence;
  if (!persistence) return;
  const changes: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(persistence.props)) {
    if (value === null || (typeof value !== "object" && typeof value !== "string")) continue;
    const before = JSON.stringify(value);
    const scrubbed = scrubValue(JSON.parse(before), SCRUB_DEPTH);
    if (JSON.stringify(scrubbed) !== before) changes[key] = scrubbed;
  }
  if (Object.keys(changes).length > 0) persistence.register(changes);
}
```

`before_send`: hold for the verdict first (return `null`), then add the common
properties and attribution, reduce `$current_url` / `$referrer`, scrub the
persisted store, return `scrubUrls(event)`.

## Workspace verdict

```ts
export const WORKSPACE_VERDICT_TTL_MS = 10 * 60_000;
const HELD_EVENT_LIMIT = 50;

export function verifyWorkspace(): Promise<void> {
  state.verifying ??= (async () => {
    try {
      if (readAnalyticsConsent() !== "granted") return;
      const posthog = await initProductAnalytics();
      const aid = unconfirmedWorkspace(posthog);
      if (!posthog || !aid) return;
      let confirmed = false;
      try {
        const res = await fetch("/api/auth/session", { cache: "no-store" });
        if (res.ok) confirmed = (await res.json()).data?.analytics_id === aid;
      } catch { /* an unreadable session is not a confirmation */ }
      // The page may have left the state the verdict is about.
      if (readAnalyticsConsent() !== "granted" || unconfirmedWorkspace(posthog) !== aid) {
        state.heldEvents = [];
        return;
      }
      if (confirmed) confirmWorkspace(posthog, aid); // flags on, expiry timer, release held
      else resetAnalytics();                         // drop held, drop queues, reset, re-apply consent
    } finally {
      state.verifying = null;
    }
  })();
  return state.verifying;
}
```

Run it when posthog-js starts with consent, on client navigation once the
confirmation is stale, from a site-wide identity mount, and before a survey
answer is captured. The session route answers the pseudonymous id; the server
answers `410` for an erased workspace and `503` when it cannot read that state,
and the route maps both to "no id".

`resetAnalytics` empties `_retryQueue._queue` and `_requestQueue._queue` when
present (private to posthog-js; tolerate their absence), calls `reset()` and
re-applies the stored consent.

## Test matrix

Unit (vitest, posthog-js mocked), one file per concern:

| File | Cases |
|---|---|
| consent | pending: no opt-in call, flags disabled; denied: `opt_out_capturing`, held dropped; granted: opt-in, persisted scrub, flag reload; cleared: `clear_opt_in_out_capturing` |
| scrub | query and fragment removed from `properties`, top-level `$set`/`$set_once`, nested `$set`/`$set_once`, arrays, depth > 3; persisted store keys rewritten via `register`; non-URL strings untouched |
| workspace verdict | same id confirms and releases held; other id, 410, 503, network error reset; consent withdrawn mid-fetch: 0 captures, 0 flag reloads, last `set_config` disables flags; identity changed mid-fetch: 0 captures; cap of 50 held; snapshots never held; expiry turns flags off; reset empties queues; erasure wait ≥ TTL + forwarder tick |
| identify | no consent: no call; bad id pattern: no call; different stored id: reset then opt-in then identify; persisted scrub after identify |
| flags | `control` without consent, before load, for an undeclared variant; declared variant with consent |
| survey | open text and other types not rendered; answers outside choices or scale dropped; `$survey_response_<question id>` keys; consent listener after mount; workspace verified before capture |
| replay | starts only with consent on replay routes; stops on leaving and on withdrawal; config frozen |
| attribution | contract parity with the shared JSON; signup body carries campaign fields only with consent, discovery source always |

Browser (Playwright, production build with a dummy project token, every
PostHog request served by a local fake; AllSource
`tooling/e2e/tests/analytics/posthog-fake.ts`):

- pending: `$pageview` captured, no `ph_` cookie or localStorage, zero `/flags`;
- denied: one localStorage key matching `^__ph_opt_in_out_`, zero `/flags`;
- grant without reload: `/flags` called, distinct id not the cookieless sentinel and equal after reload, zero `/logs` or conversations requests;
- for pending and granted: open a URL with `?token=...&email=...`, capture a probe; no decoded body contains `token=`, the token, or the email in either encoding, and no URL property contains `?`;
- a declared flag variant reaches only a consented visitor;
- replay loads the recorder only with consent on a replay route, and every `pre`/`code` there sits inside `.ph-no-capture`; never without consent.

Fake essentials: route `https://<region>(-assets)?.i.posthog.com/`, decode
gzip and `data=` base64 bodies, answer remote config with
`sessionRecording.endpoint` so replay gating is the app's, serve the real
`lazy-recorder.js`, and override `navigator.webdriver` / `userAgentData` plus a
desktop user agent, because posthog-js drops headless traffic as bots.

Wire both into CI as their own job (AllSource `web-growth-analytics`): the
unit files by name, a production build with `NEXT_PUBLIC_POSTHOG_KEY` set,
then the Playwright config. Every step under `timeout -k 15 <= 290`.
