# Flows: supervisor, conductors, rounds

A flow is one multi-step piece of work (for example a ritual epic: Spec,
review rounds, Plan, Build, Review, Ship). Each flow has a **conductor**, an
interactive session that owns the flow to the end. A **supervisor** session
starts the conductors, relays the owner's decisions and watches across flows.

```
owner
  └─ supervisor            reads conductors, relays decisions, owns no flow
       ├─ <a>-conductor    owns flow a; starts its own reviewers/builders
       │    ├─ <a>-review-1a, <a>-review-1b
       │    └─ <a>-review-2a ...
       └─ <b>-conductor
```

## Handoff file per conductor

The conductor's whole task lives in one file, `<handoff-dir>/<flow>-conductor.md`:

- the repo, the tracker epic, the step the flow is at, the files it reads first;
- what it may do (network, push, tracker writes) and what it must not
  (other flows' branches, `main`, approving its own design);
- how it starts children: exact `hc run` line, naming (`<flow>-review-<round><letter>`),
  `--no-parent --outlive-parent`, round cap (three design-review rounds);
- the build lock and where build directories go;
- how it reports: to the owner in its own terminal; to the supervisor with
  `hc send <supervisor> "<flow>-conductor: <step> done at <sha> (ls-remote confirms). Next: <step>."`;
- that it never estimates in time.

Launch line: `"Read <handoff-file> and follow it exactly. It is your task from
the session that started this flow."` A flow under close supervision adds
`"Ask before every change."`

## Spawn and place

```sh
hc run --bg --no-parent --outlive-parent --name <flow>-conductor \
  --label flow=<flow> --cwd <repo> claude --permission-mode <mode> "<launch line>"
```

`--no-parent` so the conductor survives the supervisor's crash and is not
counted as its child. Give each conductor its own Herdr tab so the owner can
answer its prompts directly; `herdr-app --skill` has the tab and placement
commands, and `hc label <t> herdr.space=<space-id>` keeps it in the right space.

## Supervise

- **Watch by label**, under a Monitor: `cos hc watch --label flow=<flow>` (or
  several `--label`s). Re-arm the Monitor when it expires.
- **Read before relaying.** On each event, `hc read <conductor> --lines 0`, then
  check the artifact the conductor named.
- **Relay decisions verbatim and dated**, to the conductor that asked:
  `"Owner decision (YYYY-MM-DD): <question> -> <answer>."` Never decide for the owner.
- **Cross-flow effects are yours to route.** One flow collapsing or rebasing a
  shared branch breaks every flow stacked on it; tell each affected conductor
  the new head and what it must do (restack with a pinned lease, prove the diff
  is unchanged).
- **Overrule narrowing.** A conductor that shrinks a gate to make it fit the
  time cap is told to restore it and split the work instead.

## Review rounds

A conductor kills a round's reviewers before starting the next
(`hc kill <flow>-review-1a; hc rm <flow>-review-1a`), and suffixes the new round.
Reviewers are read-only, write their report to a file, and send its path.
Idle finished reviewers hold memory: clean every round.

## End of a flow

The conductor writes its Reflect report, then reports DONE. The supervisor
verifies the merge or PR state on the forge, then `hc kill` and `hc rm` the
conductor. Leftover rounds under its name are cleaned first.
