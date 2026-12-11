# pr-pipeline

Buckets every open pull request as `ready`, `needs-review`,
`needs-implementation`, `blocked` or `draft`. A review skill drives it and adds
the reviews.

`--repo` and `--trunk` default to `[pr-pipeline] repo` and `trunk` in the file
`--config` names (default `gates.toml`).

```bash
pr-pipeline triage --repo owner/name        # or [pr-pipeline] repo in gates.toml
pr-pipeline render
pr-pipeline marker --sha <head> --lane code --verdict findings:2
```

`triage` fetches the trunk and each PR head, computes mergeability with
`git merge-tree` against the fetched trunk, reads commit authors per PR, and
reads the latest `<!-- pr-pipeline … -->` marker from each PR's reviews. Output:
`~/.local/state/pr-pipeline/board.json` (`--out` to change). `--no-fetch` uses
the commits already present.

## Buckets

| Bucket | When |
|---|---|
| `ready` | reviewed clean at the current head, merges cleanly, one commit per author |
| `needs-implementation` | labelled `needs-implementation`: it specifies behaviour that does not exist yet and merges only with that work. Wins over every bucket but `draft`, still lists any blocking reason, and asks for no review. Remove the label when the implementation lands on the PR |
| `blocked` | conflict, unknown mergeability, stacked on another branch, an author with several commits, open findings, contradicted or unchecked doc claims |
| `needs-review` | none of the above, and no review at the current head (or the catalog was unreachable) |
| `draft` | draft PRs, skipped |

A blocking reason wins over a review request: no review is spent on a head that
has to change.

## Exit codes

| Exit | Meaning |
|---|---|
| 0 | Board written |
| 2 | `gh` or `git` failed, a file could not be read or written, or bad arguments. No board is written |
