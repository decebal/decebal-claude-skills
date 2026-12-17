---
name: protobuf-grpc
description: Transport layers for services and browser clients — choosing between HTTP/JSON, gRPC, gRPC-Web/Connect, WebSockets and Server-Sent Events, framing and serialization (Protocol Buffers, JSON), the buf workflow, the encrypted Envelope pattern, and wire-safe schema evolution. Use when choosing or changing how two processes talk, or when working with proto files, protobuf, gRPC, buf generate or proto sync. Triggers on: "which transport", "WebSocket vs SSE", "gRPC-Web", "proto files", "protobuf", "gRPC", "buf generate", "proto sync", "protocol buffers".
---

# Transport layers, Protocol Buffers and gRPC

A transport decision has three layers, and each is chosen separately:

1. **Channel**: how bytes move. HTTP request/response, an HTTP/2 stream, a
   WebSocket, a Server-Sent Events stream.
2. **Framing and serialization**: how a message is cut out of the byte stream and
   encoded. JSON text, Protocol Buffers binary, a hand-written encoder.
3. **Contract**: where the message shapes are defined and how they change without
   breaking the other side. An OpenAPI document, a `.proto` schema, a schema lock.

"We use gRPC" fixes all three. "We use WebSockets" fixes only the first; framing,
correlation and the contract are still yours to choose.

## Check the repo first

A repo that already has a transport, a wire encoder or a schema gate (a checked-in
schema lock, a `scripts/check-*` gate, a rule file under `.claude/rules/`) has
already chosen. Follow its rule and extend what is there. Do not add a second
transport, `buf` codegen or a second protobuf runtime beside it.

## Pick the channel

| Need | Channel | Why |
|---|---|---|
| Request/response, public or third-party callers | HTTP + JSON | every client and tool speaks it; caches and proxies understand it |
| Request/response and streaming between services you own | gRPC (HTTP/2) | typed contract, deadlines, cancellation, server and bidirectional streams |
| Typed RPC from a browser | gRPC-Web or the Connect protocol (Connect-ES) | browsers cannot read HTTP/2 trailers, so raw gRPC is unreachable |
| Server pushes events to a browser, client rarely talks back | Server-Sent Events | plain HTTP, auto-reconnect with `Last-Event-ID`, text only |
| Both sides send at any time, low latency, binary | WebSocket | full duplex over one connection; you own framing, correlation, reconnect |

Detail, including what each channel leaves to you (reconnect, backpressure,
correlation, auth on upgrade): [references/transports.md](references/transports.md).

## Serialization: binary on the wire, JSON for humans

Protocol Buffers give a schema, generated types and a compact binary encoding.
JSON is the right wire format where humans or third parties read it. Where the
schema is protobuf, send binary on the wire and keep JSON for logs and tests.

protobuf-es v2 is schema-function based: you pass the generated `*Schema` to free
functions.

```ts
import { create, toBinary, fromBinary, toJson } from "@bufbuild/protobuf";
import { PingSchema } from "./gen/ping_pb";

const msg = create(PingSchema, { id: 1n });
const bytes = toBinary(PingSchema, msg);        // Uint8Array, the wire format
const back  = fromBinary(PingSchema, bytes);
const debug = toJson(PingSchema, msg);          // logs and tests only
```

Over a WebSocket, send **binary frames**, never text:

```ts
ws.binaryType = "arraybuffer";
ws.send(toBinary(PingSchema, msg));
ws.onmessage = (e) => fromBinary(PingSchema, new Uint8Array(e.data));
```

## Pick the codegen before writing a `.proto`

The wrong runtime is expensive to unwind once the schema and call sites exist.

- **Toolchain: `buf` over raw `protoc`.** One YAML config, built-in lint and
  breaking-change detection, remote or local plugins.
- **TypeScript runtime: `protobuf-es` (`@bufbuild/protobuf`) over `google-protobuf`.**
  `google-protobuf` is CommonJS and not tree-shakeable, and its generated code has
  carried a `Function('return this')()` fallback that a strict Content Security
  Policy without `unsafe-eval` blocks if it is reached. `protobuf-es` is ESM,
  tree-shakeable and uses no `eval` or `Function`.
- **gRPC-Web from a browser: Connect-ES** (`@connectrpc/connect` +
  `@connectrpc/connect-web`), built on `protobuf-es`.

Full matrix: [references/codegen-comparison.md](references/codegen-comparison.md).

## The core loop

`buf` is one Go binary. Run it whichever way the repo already runs tools; none is
required:

| How | Command |
|---|---|
| Bun | `bunx @bufbuild/buf <cmd>` |
| npm | `npx @bufbuild/buf <cmd>` |
| Homebrew | `brew install bufbuild/buf/buf`, then `buf <cmd>` |
| Binary | a release from `github.com/bufbuild/buf/releases` on `PATH`, then `buf <cmd>` |

The package-runner routes pin the version in `package.json`; the other two pin it
wherever the repo pins tools.

```bash
buf lint        # 1. lint proto/ against buf.yaml
buf generate    # 2. generate typed code per buf.gen.yaml
                # 3. import the generated code; commit it
```

**Commit the generated files.** Downstream builds and CI then compile without the
buf toolchain, and a reviewer sees the wire types change. Config and commands:
[references/buf-toolchain.md](references/buf-toolchain.md).

## The Envelope pattern

On a channel you frame yourself (a WebSocket, a raw stream), wrap every message in
one typed `Envelope`: an IV and a ciphertext, AES-256-GCM with a fresh random
96-bit IV per message. **Never reuse an (IV, key) pair.** The sequence number and
the inner message type travel inside the ciphertext, so an observer sees neither.
Proto and code: [references/envelope-encryption.md](references/envelope-encryption.md).
WebCrypto rules (IV, randomness, hashing, key handling):
[references/encryption-patterns.md](references/encryption-patterns.md).

## Backward compatibility is a wire contract

- **Field numbers are immutable.** Never reuse or renumber one; a decoder keys off
  the number, not the name.
- **Adding fields is safe** with a new, never-used number.
- **`reserved`** the numbers and names of removed fields.
- **Enforce it in CI** with `buf breaking` against the trunk.

The same holds for any contract: a renamed JSON field breaks every client still
running the old build. Rules, enum zero values and well-known types:
[references/backward-compatibility.md](references/backward-compatibility.md).

## Cross-repo `.proto` sync

Keep shared schemas in one place, sync with provenance (a `VERSION` file) and
commit generated code downstream. Never hand-copy.
[references/proto-sync-patterns.md](references/proto-sync-patterns.md).

## References

- [references/transports.md](references/transports.md): each channel, what it gives you and what it leaves to you.
- [references/buf-toolchain.md](references/buf-toolchain.md): `buf.yaml`, `buf.gen.yaml`, lint, generate, breaking, format.
- [references/codegen-comparison.md](references/codegen-comparison.md): protobuf-es, google-protobuf, ts-proto, protoc-gen-grpc-web.
- [references/proto-sync-patterns.md](references/proto-sync-patterns.md): proto package, VERSION provenance, downstream commit.
- [references/envelope-encryption.md](references/envelope-encryption.md): Envelope proto, AES-256-GCM, sequence correlation.
- [references/encryption-patterns.md](references/encryption-patterns.md): WebCrypto AES-GCM, randomness, hashing, keys.
- [references/backward-compatibility.md](references/backward-compatibility.md): field numbers, `reserved`, enum zero, `buf breaking`.

Adding a dependency? Keep the graph lean:
[../../rules/dependency-hygiene.md](../../rules/dependency-hygiene.md). Never assert
a generated symbol or wire value from memory; read the generated file:
[../../rules/evidence-discipline.md](../../rules/evidence-discipline.md).
