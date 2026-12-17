# Fastify handlers under bun:test — `app.inject()`, no port

Read this only when the repo's `package.json` depends on `fastify`.

Fastify's `inject` (via light-my-request) drives the full route/middleware stack
in-memory. Nothing listens, so it is un-hangable by construction — never `app.listen()`
in a test.

```ts
import { test, expect, beforeAll, afterAll } from "bun:test";
import { build } from "./app"; // returns a configured Fastify instance

let app: Awaited<ReturnType<typeof build>>;
beforeAll(async () => { app = build(); await app.ready(); });
afterAll(async () => { await app.close(); });

test("POST /users validates and creates", async () => {
  const res = await app.inject({
    method: "POST",
    url: "/users",
    payload: { name: "Ada" },
  });
  expect(res.statusCode).toBe(201);
  expect(res.json()).toMatchObject({ name: "Ada" });
});
```

`res.statusCode`, `res.json()`, `res.body`, and `res.headers` are available without a
socket. Call `app.close()` in `afterAll` so plugin `onClose` hooks (DB pools, timers)
actually run.
