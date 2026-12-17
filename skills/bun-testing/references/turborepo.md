# Turborepo caching for bun tests

Read this only when the repo has a `turbo.json`.

Cache the test task so unchanged packages don't re-run. Coverage output is an artifact,
so declare it as an output or Turbo will cache an empty result:

```json
{
  "tasks": {
    "test": {
      "dependsOn": ["^build"],
      "outputs": ["coverage/**"],
      "cache": true
    }
  }
}
```

Run with `bunx turbo run test`. Turbo keys the cache on file hashes + task inputs; a hit
replays stdout and the `coverage/` dir without spawning Bun. Add env vars the tests read
to `globalEnv`/`env` so a cache hit can't mask an env-dependent result — the same
"absence that looks like a pass" trap as a test run that ran zero tests.
