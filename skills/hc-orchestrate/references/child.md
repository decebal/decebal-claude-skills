# Child contract

Paste this into a brief, or tell the child to read it. It applies to lanes,
conductors and reviewers alike.

## Who you answer to

Your first message names your parent: `<hc from="t7 name" reach="hc send t7 ...">`
or the brief says which terminal. Report there with `hc send <parent> "..."`.
If the brief says to report to the owner in your own terminal, do that and send
the supervisor a one-line copy.

## Report format

One line each, prefixed with your name, sent at each milestone and never just to
acknowledge:

```
STANDUP <name>: <state> | next: <step> | blocker: <none|what>
DONE <name>: <result> at <sha or path> (<how verified>)
BLOCKED <name>: <what> | need: <decision or access> | options: <a (recommended) / b>
```

Long results go in a file; send the path. State what you verified and what you
did not. "Pushed" means `git ls-remote` shows your SHA, not that `git push`
returned 0.

## Your role

The brief names it. A **builder** edits only the files the roster gives it. A
**tester** writes tests from the spec and the brief, not from the builder's
code, and edits only test files. A **reviewer**, **scout** or **investigator**
edits nothing in the repo: it writes findings to the file its brief names and
sends the path. Siblings do not message each other; the parent routes.

## Questions

Ask your parent through `hc send` with a BLOCKED line, not in your own chat, unless
the brief says the owner answers you directly. Do not open a question dialog
when a parent relays to you: your next incoming message would answer it.

## Limits

- Stay in your scope: your worktree, your files. Report any file you touched
  outside it.
- Start no terminals, workflows or agents unless the brief grants it, and then
  only the kind and count it names.
- No push, merge, ready-for-review, release or tracker write without the token
  the brief names (`GATES GO <head>`). A pi lane gets no token: it commits in
  its clone, writes its report to the path its task names, and stops; it has
  no `hc` and no network.
- Builds run under the shared lock (`cos lock run -- <cmd>` or the brief's
  wrapper), one at a time. Never narrow a gate to fit the time cap; split it.
- On `"Stop now"` from your parent: finish the current tool call, start nothing
  new, report state.
- On `DISK STOP`: start no build; delete only your own rebuildable output.

## Finish

Send DONE with the evidence, then stop. Do not clean up other terminals. Your
parent kills and removes yours.
