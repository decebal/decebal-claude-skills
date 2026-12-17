---
name: forge-ticketing
description: "Census one repository's Jira project — issue types, statuses and the transitions between them, fields, labels actually in use, fix versions, epics, the planning surface it mirrors, and the repo's own branch and PR-title conventions — then write a ticketing skill calibrated to it: filing tickets in house style, keeping a ticket's status current while work moves, reconciling, and verifying every write with a read. Use when a repo needs its own Jira ticketing skill, when asked to generate, forge, bootstrap or port the ticketing skill into a codebase, when tickets keep landing with the wrong labels, type or status, or when an existing ticketing skill has drifted from the project it files into."
---

# forge-ticketing

Writes a **ticketing** skill into this repository: the agent's guide to filing, moving and
reconciling tickets in the Jira project this repo's work is tracked in.

The skill has two halves, and they come from different places:

| Half | Source | Example |
|---|---|---|
| **Mechanisms** — true in any Jira project | `references/emitted-skill-template.md`, reproduced verbatim | check for a duplicate before creating; a write's response proves nothing, read it back; pick a transition by its target status, never its name |
| **Coordinates** — true in this project only | the census below, each fact carrying the read that observed it | the project key and id, its statuses, which labels are a collection and which are noise, the fix-version naming, the field that flags a breaking change |

A ticketing skill with the wrong coordinates is worse than none: it files a ticket under a label
nobody filters on, or moves it through a status the board hides, and every response says
success. So this skill is a **census**, not a copy.

## The one rule

> Every line written into the generated skill is either **(a)** a mechanism from the template,
> or **(b)** a fact this run observed, carrying the read that observed it.

A slot the census could not fill is emitted as `UNVERIFIED:` naming the question and the read
that would settle it, never filled with a plausible default. Two corollaries:

**A section with no local equivalent is deleted, not translated.** A project with no upstream
planning surface gets no mirror job. A project with no fix versions gets no fix-version rule. An
empty section reads like a rule that applies and is satisfied.

**Labels in use are not a label collection.** The census reports what exists, with counts. Which
labels the team *means* to apply is the author's call (interview), and the generated skill says
so. A tally promoted silently to a policy files every new ticket under last quarter's noise.

## 1. Arguments

```
/forge-ticketing [--project <KEY>] [--out <dir>] [--name <skill-name>]
                 [--interview | --no-interview] [--update] [--dry-run]
```

| Input | Effect |
|---|---|
| *(nothing)* | find the project key from the repo (T0), census it, write to `.claude/skills/<name>/`, interview on what the census could not settle |
| `--project` | use this key; still cross-check it against the repo's title check |
| `--out <dir>` | write there instead |
| `--name` | default `ticketing`. **If the target directory exists and `--update` was not passed, stop and write nothing**: print the path and ask whether to `--update` or pick another name. A hand-written skill is never overwritten |
| `--no-interview` | census only; every unsettled slot ships as `UNVERIFIED:` |
| `--update` | re-census; facts are **replaced**, prose between `<!-- keep -->` fences is preserved, every changed fact is printed as a diff |
| `--dry-run` | print the census and the file list; write nothing |

**Reads only.** The census creates, edits and transitions nothing in Jira or the planning
surface, and writes no branch, commit or push in the repo. A forge that files a test ticket to
see what happens has left a ticket behind.

## 2. Tools

The census runs through whichever Atlassian connector the session has. Tool names, parameter
shapes and capabilities differ between connectors, and the person running the emitted skill may
be on a different one. So the emitted `SKILL.md` names **operations** (search, create, edit, list
transitions, transition, comment, who am I), never tool names, and `census.md` carries a
**Connector spellings** table: one row per operation, one column per connector, each cell read
from that connector's tool schema in a session. A column the run could not read is filled with
`not checked`, never copied from the other column. A skill bound to one connector's spellings
refuses to work for everyone on the other.

| Read | Rovo connector (`endpoint: v1`) | Atlassian MCP (`endpoint: v2`) |
|---|---|---|
| Projects | `getVisibleJiraProjects` | via `discover` |
| Issue types | `getJiraProjectIssueTypesMetadata` | via `discover` |
| Fields per type | `getJiraIssueTypeMetaWithFields` | via `discover` |
| Issues | `searchJiraIssuesUsingJql` | `searchJiraIssuesUsingJql` |
| Transitions | `getTransitionsForJiraIssue` | `listJiraIssueTransitions` |
| Remote links | `getJiraIssueRemoteIssueLinks` | `listJiraIssueRemoteIssueLinks` |
| Link types | `getIssueLinkTypes` | via `discover` |
| Versions | none — derive from issues' `fixVersions` | `getJiraProjectVersions` |
| Saved filters (boards) | none — `UNVERIFIED` | `listJiraFilters` |
| Current user | `atlassianUserInfo` | `atlassianUserInfo` |

The spellings table also names each write tool's parameter shape, read from the tool's schema
in the session rather than from this table: on the Rovo connector `createJiraIssue` takes labels,
fix versions and custom fields in `additional_fields`, the assignee as `assignee_account_id` and
an epic as `parent`, while `editJiraIssue` takes them in `fields`. On the Atlassian MCP connector
`createJiraIssue` takes `assignee` and a top-level `labels`, and its schema is
`additionalProperties: false`, so a Rovo-shaped call is rejected outright (reported in a real
review).

A capability the session's connector lacks is a census gap, marked `UNVERIFIED:` with the
connector that would answer it — never assumed from the other column.

## 3. The phases

| Phase | What | Judged? |
|---|---|---|
| T0 | Frame — repo, project key, existing skill, trunk, connector | mechanical |
| T1 | **Project census** — types, statuses, transitions, fields | mechanical |
| T2 | **Usage census** — labels, fix versions, epics, parenting, summary shapes | mechanical + judged |
| T3 | **Repo census** — branch, commit and PR-title conventions, the title check, PR-to-ticket cardinality | mechanical |
| T4 | **Planning-surface census** — does Jira mirror something upstream (Notion, a roadmap)? | mechanical |
| T5 | **Interview** — only what T1–T4 could not settle. At most six questions | — |
| T6 | Emit | mechanical |
| T7 | Self-audit of the emitted skill | mechanical |

Run T1–T4 inline. The reads and the exact JQL per phase: `references/jira-census.md`.

### T0 · Frame

- **Project key.** Read it from the repo, never from the directory name: the PR-title check in
  CI (`grep -rnE '[A-Z][A-Z0-9]+-[0-9]+' .github/workflows`), the instruction files' commit and
  branch rules, and `git log --format=%s -50` for the key that actually appears. Two keys
  disagreeing is a finding; ask.
- **Existing skill** at the target path → stop unless `--update`.
- **Trunk** — read it (`git symbolic-ref --short refs/remotes/origin/HEAD`), never assume `main`.
- **Connector** — which column of §2 answers.
- **Cloud id** — from `getAccessibleAtlassianResources`, recorded with the site URL.

### T1 · Project census

Per issue type: the statuses it can occupy, their status category, and the **transition graph**
sampled from one live issue per status. Per type: required fields on create, and every custom
field whose name suggests a flag the team uses (breaking change, customer, severity, component).
Record the field id beside its name; names collide and ids do not.

**Team-managed vs company-managed** changes what a status change does to board placement; record
the project style.

### T2 · Usage census

Over the most recent issues (the window is printed, never a "typical" claim):

- **Labels** with counts and the issue types they sit on. Flag case-duplicates (`Web` / `web`)
  and labels that encode something a field already owns (a release, a version, "breaking").
- **Fix versions** — their naming pattern, and the share of open issues that carry one.
- **Epics** — open ones, and the share of non-epic issues with a parent.
- **Summary shapes** per type — prefix conventions (`SDK:`, `Harness:`, `[Customer]`), imperative
  vs symptom. Report the pattern with three real summaries; the interview confirms it.
- **Statuses in use** — any status the workflow allows that no issue in the window occupies.

### T3 · Repo census

Branch naming, commit subject format, PR-title format and PR base, each from the instruction file
**and** from the last 50 merged PRs
(`gh pr list --state merged --limit 50 --json title,headRefName,baseRefName`). Tally the branch
prefixes and the bases; a prefix list written from memory drops the rare ones. When the file and
the history disagree, the history is what happens and the file is what is wanted: emit both.
Read the instruction file's branching section on **every long-lived branch** (trunk and any
integration branch): a release or hotfix flow can be committed on one and not yet on the other,
and the emitted base row cites the branch and PR it was read from. Find the check that enforces
the key in a title and whether it can block a merge
(`gh api repos/OWNER/REPO/branches/TRUNK/protection`: `404` none, `403` plan has none).

Cardinality: how many PRs name one key (`gh pr list --state all --search "<KEY>-<n> in:title"`
over a sample). More than one is common (a fix plus a back-merge, stacked PRs) and decides the
"Done waits for the last PR" rule.

### T4 · Planning-surface census

Does a Jira issue in this project mirror an item somewhere else? Sample the remote links of open
epics and grep the instruction files for `notion.so`, `app.notion.com`, `roadmap`, `EP-`. None
found → **no mirror job is emitted**, and the skill says one line: *"No upstream planning surface
observed; <the reads>."* Found → record its identifier shape, which direction each field flows,
and which fields belong to someone else. The mirror job in the template is a slot, not a default.

### T5 · Interview

Ask only what the census could not settle. The questions that are almost always open:
`references/interview.md`. Each unanswered one ships as `UNVERIFIED:` with the default the
skill falls back to stated as a default, not a fact.

### T6 · Emit

`references/emitted-skill-template.md` gives the shape and the verbatim mechanisms. Emit only the
sections the census filled.

| Emitted file | Filled from |
|---|---|
| `<out>/SKILL.md` | T0 coordinates, T1 statuses and transitions, T2 labels and versions, T3 conventions, the jobs, Verify, Reporting |
| `<out>/references/census.md` | every fact with the read that observed it, and the window it covers; the Connector spellings table |

### T7 · Self-audit

| # | Check | On failure |
|---|---|---|
| A1 | Every status, label, field id and version pattern in SKILL.md appears in `census.md` with its read | mark `UNVERIFIED:` |
| A2 | SKILL.md names operations, no connector tool names. Every filled cell in `census.md`'s Connector spellings exists in that connector, and every parameter it names (`fields`, `additional_fields`, `assignee_account_id`) is in that tool's schema | rewrite to operations or to the schema; unread cells say `not checked` |
| A3 | Every JQL in SKILL.md was run during the census and returned without error | fix it, or `query unvalidated` |
| A4 | No section is present whose census came back empty | delete it |
| A5 | No `UNVERIFIED:` was silently dropped | restore it |
| A6 | The repo's own skill check passes on the emitted files — find it with `grep -rnE '\.claude/skills|SKILL\.md' Makefile Taskfile.yml package.json scripts .husky` | fix the file; the description is written on one quoted line because some checks refuse a block scalar |

## 4. Output

```
forge-ticketing · {{repo}} · {{trunk}} · Jira {{KEY}} ({{project id}}, {{style}}) · connector {{v1|v2}}

PROJECT
  types        {{types}}
  statuses     {{per type, with category}}
  fields       {{flag fields: name → id}}
USAGE  (window: {{n}} issues, {{oldest created}} → {{newest}})
  labels       {{label (count)}} · case-dupes: {{…}} · field-owned: {{…}}
  versions     {{pattern}} · {{share}} of open issues carry one
  epics        {{n}} open · {{share}} of issues parented
REPO
  title        {{format}} · enforced by {{check}} · can block? {{YES|NO|UNKNOWN + read}}
  PRs per key  {{observed range}}
PLANNING SURFACE   {{none observed: reads | surface, id shape, field directions}}

UNVERIFIED — {{n}}
  · {{question}}        would settle: {{read, or "ask the author"}}

WROTE  {{out}}/SKILL.md  +  references/census.md

SELF-AUDIT · {{n}} facts sourced · {{n}} tools checked · {{n}} JQL validated · repo check {{pass | none found}} · {{n}} UNVERIFIED
```

## 5. What it does not do

| Not done | Why |
|---|---|
| Create, edit or transition a ticket | the census is reads |
| Promote a label tally to a label policy | the interview decides the collection |
| Emit a mirror job with no upstream surface observed | an empty ritual reads as a satisfied rule |
| Copy another project's coordinates | the reason this skill exists |
| Assign a stream, team or reviewer the census did not observe | a board filter on a label nobody sets shows nothing, and says so to nobody |
| Estimate anything in time | tickets carry `rock` / `sand` / `water` or nothing |

Verify the emitted skill the way it will be used: file one real ticket with it carrying an
assignee, a label, a parent and a fix version, read each back with JQL, and check it appears on
the board the team actually watches. A first ticket filed with none of them proves only that
`summary` works; the parameters most likely to be misnamed go untested.
