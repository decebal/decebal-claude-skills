# Spec

Write the design as the flow's ADR, have it reviewed by someone who did not write it, and get a
human to approve it. Output: `docs/adr/NNNN-<slug>.md` committed on the flow's branch, its two
reviews on the flow record, and an approved epic. The ADR is the only document Spec commits.

## The branch

Cut the flow's branch now, in its own worktree, and name it on the epic. The ADR, the code and the
product-doc edit all land on it and merge as one PR:

```bash
git fetch origin <trunk>
git worktree add -b <type>/<slug> ../<repo>-<slug> origin/<trunk>
cn task edit <epic> --append-description "ritual-branch: <type>/<slug>" --toon   # from the main checkout
```

Use the repo's branch rule (a ticket key, see the org's notes in `repo-notes.md`). Commit the ADR
there as you draft it: a hired reviewer's worktree is cut from the branch, so it reads the
committed copy. Approval is the exception — `cos ritual approve` reads the design from the main
checkout's working tree, not from the branch, so the ADR has to be put there first; see
[Approve](#approve).

## Draft (the Elephant)

The author has the full context and drafts here. EGM's `egm-draft` (writes `design_draft.md`,
turned into the ADR) runs only when the user asks for EGM ([Opt-in: EGM](../SKILL.md#opt-in-egm)).

The design is split by who reads it after the merge.

**The ADR**, `docs/adr/NNNN-<slug>.md`, the next number free on `origin/<trunk>`, in the repo's
ADR template (its `0000-template.md` or the shape of the newest ADR), indexed in the ADR README in
the same commit. Ship re-checks the number ([ship.md](ship.md)).
It is written for an engineer reading the product a year from now, and covers:

- **Decision** first, in one paragraph.
- **Context:** the system as it is, with file paths.
- **Design:** components, data flow, interfaces and their shapes, error handling.
- **Alternatives** rejected and why.
- **Security and privacy:** what is read, what is stored, what leaves the machine.
- **Consequences:** what this makes easy, what it makes hard, what it rules out.

**The flow record** gets the rest, appended as `## Spec: testing, confidence, acceptance`:

- **Testing:** which layers prove it (see the testing trophy in `plan.md`).
- **Confidence:** each piece as rock, sand or water, and what moves it up. Never a duration.
- **Acceptance:** observable checks a reviewer can run.
- **Product docs:** the page a user or operator reads for this area, and what it must say once
  this ships. Plan turns it into a story.
- **ISA test matrix**, under `ritual-full` only: per sink, tainted input refused and
  VERIFY-cleared input admitted. The rest of the Semantic ISA section is in the ADR.

The ADR states the decision as it will stand, not the flow that reached it: no review rounds, no
"discovered during", no history. Write requirements as what must be true, not as an
implementation. Name terms once and use them consistently. Mark every assumption.

Name the ADR on the epic:
`cn task edit <epic> --append-description "ritual-design: docs/adr/NNNN-<slug>.md" --toon`.

## Review (the Goldfish)

A reviewer reads only the draft and the live code, never the author's conversation. A reviewer
that read the chat inherits its blind spots.

Spawn two reviewer agents, each in a fresh context, each given only the ADR path, the text of the
record's `## Spec: testing, confidence, acceptance` section pasted into its prompt, the repo root
and its own output path, and told to check every claim against the code. Never hand a reviewer
the record id: the record holds the other reviewer's output. They never see each other's output,
and each writes its own review with a verdict line. A `cos`-hired `ritual-goldfish` may be one of the
two. EGM's `egm-review` stands in only when the user asks for EGM. `allstack spec review` is the
future replacement for the two agents; the ritual does not use it yet.

If no fresh context can start, stop: do not review in the author's context.

Each review is written to the flow's scratch directory, `<git common dir>/ritual/<epic>/`, which
git never tracks, then appended to the flow record. The scratch file exists only so
`cos ritual approve --review` has a file to read. Shell state does not carry between commands, so
every snippet here sets `R` itself:

```bash
R="$(git rev-parse --path-format=absolute --git-common-dir)/ritual/<epic>"
mkdir -p "$R"
echo "$R"    # give each reviewer the absolute path "$R/design-review-<a|b>.md"
```

```markdown
---
design: docs/adr/NNNN-<slug>.md
design-sha256: <sha256 of the ADR the reviewer read>
verdict: clean | findings
---

1. <blocking | should | nit> <section>: <problem>. Evidence: <file:line or command>. Fix: <fix>.
```

```bash
R="$(git rev-parse --path-format=absolute --git-common-dir)/ritual/<epic>"
cn task edit <record> --toon --append-description "$(printf '## Spec: design review <a|b>, round <n>\n\n'; cat "$R/design-review-<a|b>.md")"
```

A review with no `verdict:` line is not a review: send it back. On the EGM path, its
`goldfish_review_report.md` has none, so record its outcome in the review, `clean` only when it
raised nothing blocking or should-fix. Never commit a review, and never write one under `docs/`.

A hired `ritual-goldfish` works from a worktree cut at a commit, so commit the ADR on the flow's
branch before hiring it; its review stays in the agent's output, and you write it to `$R`.

Approval needs both reviews `clean` against the same digest. Resolve findings in the ADR, then
run both again; each later round overwrites its scratch file and appends a new section to the
record, so the record keeps every round. Each review records the digest it read; an edit after a
clean review needs new reviews.

## Approve

The approval is the user's decision; running the command is your job. Ask in conversation: name
the ADR, its digest and both clean reviews, and ask whether to approve. Never hand the user
the command. When they tell you to approve, run it yourself and quote their instruction in your
report:

```bash
R="$(git rev-parse --path-format=absolute --git-common-dir)/ritual/<epic>"
cos ritual approve <epic> docs/adr/NNNN-<slug>.md --by "<name>" \
  --review "$R/design-review-b.md" --yes
```

`--review` takes the later of the two clean reviews; both are on the record. Run
`cos ritual approve --help` first: if it does not list `--yes`, update `cos` yourself
(`git pull` in the chief-of-staff-v2 checkout, then `task setup`), and if that fails take the
no-`cos` path below. Never run the command without `--yes`: it waits for a terminal answer nobody
gives. Never approve on your own initiative, never infer approval from silence or from a clean
review, and never approve to unblock yourself.

It refuses unless the review names this design, its `design-sha256` matches the design's current
digest and its verdict is `clean`. Without `--yes` it asks for confirmation and refuses without a
terminal. Then it appends `ritual-approved: <path> sha256:<digest> by <name>` to the epic and runs
`cn approve <epic>`. `--without-review` replaces `--review` for designs too small to review, and
says so in the line it writes. `--by` is a name the caller types, not a verified identity.

Without `cos`, once the user tells you to approve, you compute `shasum -a 256 <design>`, append
the same line with `cn task edit <epic> --append-description`, and run `cn approve <epic>`.

### The design is on the branch; the epic is in the main checkout

`cos ritual approve` resolves `<DESIGN>` (and each `--review`) against `--repo` — the checkout that
holds the epic's `.chronis`, defaulting to the main checkout of the current directory — not the
worktree the design was committed in. The flow's design is committed on the worktree branch (see
[The branch](#the-branch)) while the main checkout sits on the trunk, so that file is not in the
main checkout's working tree and approve cannot find it. A 2026-11-18 flow lost time to exactly
this: approval only went through after the design was copied into the main checkout by hand.

Point `--repo` at the main checkout (the default) and materialize the committed ADR there from the
branch first, then remove it. The review is already outside both trees, in `$R`:

```bash
R="$(git -C <main-checkout> rev-parse --path-format=absolute --git-common-dir)/ritual/<epic>"
git -C <main-checkout> show <branch>:docs/adr/NNNN-<slug>.md \
  > <main-checkout>/docs/adr/NNNN-<slug>.md
cos ritual approve <epic> docs/adr/NNNN-<slug>.md --by "<name>" \
  --review "$R/design-review-b.md" --yes
rm <main-checkout>/docs/adr/NNNN-<slug>.md
rm -r "$R"                                                      # the record holds both reviews
```

`--repo <worktree>` does not help: `.chronis` is per-checkout, so the epic lives in the main
checkout's store, not the worktree's. The no-`cos` path above avoids the copy entirely — only the
digest string crosses: compute `shasum -a 256 <design>` in the worktree, then append the
`ritual-approved:` line and run `cn approve <epic>` against the main checkout's `.chronis`.

Then the next step is Plan ([plan.md](plan.md)).
