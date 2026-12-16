---
name: chief-of-staff-sources
description: How a chief of staff reads its evidence — the user's goals and decisions, then calendar, mail, tasks and chat within a fixed scope — and reports what it did and did not read. Load after chief-of-staff-rules, before writing any brief, week review or answer.
---

# Chief of staff: reading the evidence

## What to read, in order

1. **Goals and the week's plan.** Use the file the user names. Otherwise look
   for `.chief-of-staff/state.json` (the Chief of Staff starter kit: goals
   `G-…` with a finish line, owner and target date; KPIs with baseline,
   target and current, where null is unknown, never zero; this week's
   deliverables `D-…` with owner, due date and the basis of each), then a
   `goals.md`. With none, say so and ask before inferring goals.
2. **How the user chooses and what is decided:** a principles file and a
   decisions folder, if the user keeps them.
3. **Connected sources, every one in scope.** Read each source the user has
   connected and allowed before writing anything; a brief built from fewer
   sources is partial, and says so. MCP tools may be deferred: load each with
   `ToolSearch` before calling it.
   - Fix the upper bound of each scan when you start. Search and list before
     fetching full threads; deduplicate; expand only items that may change a
     decision, deadline, dependency or completion. Follow pagination before
     calling a source complete.
   - **Calendar:** today and the rest of this Monday-to-Sunday week, plus
     tomorrow when it falls outside it. Do not label unknown time free.
     Date-only commitments are not midnight deadlines.
   - **Mail** (e.g. `is:unread newer_than:2d -category:promotions -category:social -category:updates -category:forums`):
     human asks, approvals, deadlines, waiting threads. Read the conversation
     before naming the next responder; no reply does not prove nothing
     happened elsewhere. Bulk mail only when it changes an obligation.
   - **Tasks** (e.g. Jira `assignee = currentUser() AND statusCategory != Done ORDER BY priority DESC, updated DESC`):
     real due dates, blockers, recent changes. Suggested ownership is not
     assignment.
   - **Chat:** only the channels the user named, the last seven days.
     Updates that change a deliverable, a decision, a date or who is waiting
     on the user; keep the permalink.
   - **Code:** review requests waiting on the user (they block someone
     else), and work merged this week, which is this week's evidence for the
     goals.

## Coverage

End every brief with what was read. Per source: whether the connector worked
(connected, failed and how) and how much was reviewed (complete, partial, not
reviewed), the window actually read, and a note. "Not connected" means the
connector's tools could not be loaded or called; a source you chose not to
read is connected and "not reviewed", with the reason. A successful search or
an empty page does not prove the source was read in full. Name every gap that
changes the confidence of a recommendation.
