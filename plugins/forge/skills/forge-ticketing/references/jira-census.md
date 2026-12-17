# Jira census — the reads

Every read below is non-mutating. Record each result in the emitted `references/census.md` with
the read beside it and the date it ran.

## T0

| Fact | Read |
|---|---|
| Cloud id + site | `getAccessibleAtlassianResources` |
| Project id, name, style | `getVisibleJiraProjects` (search by key); `simplified: true` or `style: next-gen` = team-managed |
| Current user | `atlassianUserInfo` → `account_id` |
| Key the repo uses | `git log --format=%s -50`, `gh pr list --state merged --limit 50 --json title,headRefName`, the CI title check |

## T1

| Fact | Read |
|---|---|
| Issue types | `getJiraProjectIssueTypesMetadata` on the key |
| Create fields per type | `getJiraIssueTypeMetaWithFields` per type id; keep `required: true` and every custom field |
| Statuses per type | `project = KEY AND issuetype = "<type>"` with `fields: ["status"]`, distinct names; JQL sees only occupied statuses, so add the targets found in the transitions read |
| Transition graph | `getTransitionsForJiraIssue` / `listJiraIssueTransitions` on one open issue per status; record `id → target status` |
| Link types | `getIssueLinkTypes` |

Transition names on team-managed projects are often free text (`Allocate`, `Plan for
development`) that says nothing about the target. The emitted skill picks by target status, so
record the target, not the name.

## T2

Pull a window: `project = KEY ORDER BY created DESC`, `maxResults: 100`, fields
`["summary","status","issuetype","labels","parent","fixVersions","assignee"]`. The connector may
spill a large result to a file; reduce it with `jq`, for example:

```bash
jq -r '.issues.nodes[] | [.key, .fields.issuetype.name, .fields.status.name,
  ((.fields.labels // []) | join(",")), (.fields.parent.key // "-"),
  ((.fields.fixVersions // []) | map(.name) | join(",")), .fields.summary] | @tsv' <file>
```

| Fact | Derivation |
|---|---|
| Label counts | tally over the window; per label, the types it sits on |
| Case duplicates | labels equal under lowercase |
| Field-owned labels | labels matching a version (`\d+\.\d+`), `release`, `breaking`, `LTS`, a sprint |
| Fix-version pattern | distinct `fixVersions` names; share of open issues carrying one |
| Parenting | share of non-epic issues with `parent`; open epics: `project = KEY AND issuetype = Epic AND statusCategory != Done` |
| Summary shapes | per type, leading `Word:` / `[Word]` prefixes with counts, three examples each |
| Prefix → type | for any prefix that names a kind of work (`Spike`, `Investigate`), `summary ~ "<prefix>"` across all time with the type tallied; a prefix filed under several types is a mix, never a rule |
| Unused statuses | workflow targets from T1 that no issue in the window occupies |

Print the window (`n` issues, oldest and newest `created`). A tally with no window is a claim
about the project; with one, it is a claim about a sample.

## T3

| Fact | Read |
|---|---|
| Title format | the instruction files + the 50 merged titles; emit both when they disagree |
| Branch prefixes | `gh pr list --state merged --limit 50 --json headRefName`, tallied by the part before `/` |
| PR bases | same read, `baseRefName`, tallied |
| Release and hotfix flows | the instruction file's branching section read on each long-lived branch (`git show origin/<branch>:CLAUDE.md`); record which branch carries it and the PR that landed it |
| Title check | `grep -rlnE 'jira|[A-Z]+-\[0-9\]|ticket' .github/workflows`, then read the job |
| Can it block? | `gh api repos/OWNER/REPO/branches/TRUNK/protection` and `.../rulesets` |
| PRs per key | for 10 keys from the window: `gh pr list --repo OWNER/REPO --state all --search "KEY-n in:title" --json number,title,baseRefName` keeping titles that name exactly that key |

## T4

| Fact | Read |
|---|---|
| Remote links on epics | `getJiraIssueRemoteIssueLinks` on every open epic (cap 20) |
| Instruction-file mentions | `grep -rniE 'notion\.so|app\.notion\.com|roadmap|EP-[0-9]+' CLAUDE.md AGENTS.md .claude docs` |

A mirror exists when epics carry links of one recognisable shape. Record the shape, then ask the
author (T5) which fields each side owns before emitting a mirror job.
