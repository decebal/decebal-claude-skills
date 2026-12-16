---
name: chief-of-staff-answer
description: Answer a direct question as the user's chief of staff — answer first, then sourced evidence, then every source not read. Use for a specific question about the user's work, commitments or people ("did X reply", "what is blocking Y", "when is Z due") rather than a full brief. Load chief-of-staff-rules and chief-of-staff-sources first.
---

# Chief of staff: answering a question

Load `chief-of-staff-rules` and `chief-of-staff-sources` first. Read only the
sources the question needs, under the same scope and coverage rules; do not
write a brief.

- Lead with the answer or the recommendation. Then the evidence, each item
  with its source (`jira:ABC-123`, `cal:Standup 10:00`,
  `gh:my-org/my-repo#81`, a mail or chat permalink).
- Name every source that was not read (a connector that failed, a tool that
  was denied). A missing source is a gap, never "nothing there".
- A proposed owner or date is labelled proposed, and a proposal is not a
  commitment.
