# Growth instruments

Create every object as a draft, read it back by id, list the ids for the
owner, and launch only on the owner's yes. AllSource's set (2026-12-19):
funnel insight `RH8Bsixn`, experiment 129122, survey
`01a28e4e-1688-0000-8b83-a4941bfca934`.

## Activation funnel

Steps: `$pageview` → `signup` → the bet's activation milestones (AllSource:
`first_event` → `first_query`) → `paid`.

Filters on every step: `bet=<bet>`, `traffic_role=production`,
`analytics_test=false`; on `signup`: `backfilled` is not `true`. Window 30
days over the last 90. Breakdowns worth saving: `campaign_source`,
`ai_referral`, `discovery_source`.

The visit-to-signup step joins only consented visitors (the identify merge);
server outcomes exist for every workspace. Say this next to any number read
off the funnel.

## First experiment

- Flag key from the client's closed set (C13), variants `control` plus one;
  50/50.
- Primary metric: the first activation milestone (AllSource: `first_event`),
  never a click.
- Created as a draft with the flag inactive.
- Sample is consented visitors only: at a few hundred visitors a month,
  significance takes weeks. State that to the owner before launch.

## Survey

- Type `api` (the app renders it; the popover would render any question type).
- Questions: `single_choice`, `multiple_choice` and `rating` only; no open
  text, no "other" with free text.
- Targeting: the onboarding URL (AllSource: `url icontains /onboarding`).
- Draft until launch.

AllSource's questions, as a starting point: "What got in the way, if anything,
during setup?" (single choice, 5), "How clear was setup?" (rating 1-5), "What
will you build with <bet>?" (multiple choice, 5).

## Launch

After the owner's yes: start the experiment (activates the flag), start the
survey, read both back, record the start time in the bet's runbook.
