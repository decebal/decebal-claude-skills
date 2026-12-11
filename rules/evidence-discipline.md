# Evidence discipline

Look at the artifact, not at a number reporting on it.

## Check the destination before trusting an absence at the source

An absence carries no explanation: the same empty output means "your work is
gone" and "your work arrived and the source was tidied up", which call for
opposite responses. Confirm the artifact at the destination first, then read
the absence. After a merge the forge deletes the branch, so `git ls-remote
origin <branch>` is empty exactly as for a push that never landed:

```bash
git show origin/main:<path> | grep <the-change>  # first: is it there?
git ls-remote origin "$B"                        # then: empty means cleaned up
```

Each row below is a real incident where a proxy stood in for the artifact:

| Absence at the source | Innocent meaning | Alarming meaning |
|---|---|---|
| `ls-remote` empty | branch auto-deleted on merge | push never landed |
| push exit code `0` | it worked | a trailing pipe owns the code; the gate failed |
| empty `grep`/`diff` | not there | filtered, wrong ref, or rewritten by a wrapper |
| log file 0 bytes | nothing yet | output buffered |
| test filter matched nothing | no such test | the suite never ran |
| `pgrep` count 0 | idle | wrong pattern (`-f` self-matches; use `-x`) |
| zero rows | no such data | wrong store |

A test that passes by never running is the same failure; see
[testing-gates.md](testing-gates.md).

## Read runtime and store state, never guess it

A claim about a running system or data store (a toggle, a config default, an
allowlist, who changed what) comes from the data you just read, not memory or
"it defaults to X".

- Answer from the store that holds the answer, and say which one you read. A
  local store and a hosted per-tenant store are not interchangeable, and the
  wrong one returns an empty result that reads as "no such data".
- When the tools or files are present, read them; never claim they are
  unreachable. When they are genuinely absent (cloud or fresh machine), say
  which store you tried and what was missing.
- Probe a data tool's stats first. Old dates, tiny counts or missing record
  types mean it points at a dev or archived copy; find the live one.
- A 0-byte file in a WAL-backed store is normal; the data is in the segments.
- Read a store through its own engine or a tool built on its library, never an
  ad-hoc engine (`duckdb`, a Python script) or `grep` over its files: those skip
  the unfolded log tail and the schema. If the store's tool cannot answer, build
  the missing tool.
- Fold the history for current state, last writer wins by timestamp.
- For a compound refusal (`allowed = feature_on && domain_permitted`), read each
  conjunct's state before naming the cause.

## A model's words are a claim

An agent's, subagent's or log line's report of what it did is testimony. Check
the calls, diffs or rows before repeating it to someone who will decide on it.
