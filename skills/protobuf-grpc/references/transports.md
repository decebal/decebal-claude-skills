# Transports: what each gives you and what it leaves to you

Pick the channel by who talks first, how often, and who the callers are. Then list
what the channel does *not* do, because that list is the code you will write.

## HTTP request/response + JSON

**Gives:** universal clients, caching (`Cache-Control`, `ETag`), proxies, status
codes, easy debugging with `curl`.

**Leaves to you:**
- A contract. Write it down (OpenAPI, JSON Schema, or a shared types package) and
  check it in CI; an undocumented JSON shape drifts per handler.
- Idempotency for retries. `GET`, `PUT` and `DELETE` are idempotent by definition;
  a retried `POST` needs an idempotency key or it creates twice.
- Timeouts on the client. A fetch with no deadline waits as long as the server lets it.

Use for public APIs, third-party callers, and anything a browser loads once.

## gRPC (HTTP/2)

**Gives:** a `.proto` contract with generated clients and servers, binary protobuf
encoding, deadlines that propagate, cancellation, and four call shapes (unary,
server stream, client stream, bidirectional stream). Status codes in trailers.

**Leaves to you:**
- Load balancing. HTTP/2 multiplexes calls on one long-lived connection, so a
  connection-level (L4) balancer pins a client to one backend. Use an L7 proxy or
  client-side balancing.
- A deadline on every call. gRPC propagates one if you set it; it does not invent one.
- Browser reach. See gRPC-Web.

Use between services you own.

## gRPC-Web and the Connect protocol

Browsers cannot read HTTP/2 trailers or control framing, so raw gRPC does not work
from a page. gRPC-Web moves the status into the body; the Connect protocol speaks
plain HTTP POST with protobuf or JSON bodies and also serves gRPC and gRPC-Web from
the same handler.

**Gives:** the same `.proto` contract and generated client in the browser
(Connect-ES: `createClient(Service, transport)`), unary and server-streaming calls.

**Leaves to you:**
- A proxy or a Connect-capable server. gRPC-Web needs a translating proxy (Envoy)
  in front of a plain gRPC server, unless the server speaks gRPC-Web itself.
- Client streaming and bidirectional streaming. Browsers cannot send a streaming
  request body over fetch in general, so plan on unary + server streaming only.
- CORS, including the custom headers the protocol sends.

## Server-Sent Events

**Gives:** a server-to-client event stream over plain HTTP (`text/event-stream`),
built-in reconnect in `EventSource`, and resume with `Last-Event-ID` if the server
assigns event ids.

**Leaves to you:**
- The client-to-server direction: use ordinary HTTP requests.
- Binary data. SSE is UTF-8 text; base64 a binary payload or pick a WebSocket.
- Auth headers. `EventSource` cannot set custom headers; use a cookie or a
  short-lived token in the URL, and keep that token out of access logs.
- Connection limits. Over HTTP/1.1 a browser allows a handful of connections per
  origin, and each open SSE stream holds one. HTTP/2 multiplexes them.

Use for notifications, progress, and live feeds where the client mostly listens.

## WebSocket

**Gives:** one full-duplex connection, text or binary frames, low per-message
overhead after the upgrade.

**Leaves to you, all of it:**
- **Framing and serialization.** A WebSocket frame is a byte blob. Decide the
  encoding (protobuf binary frames, or JSON text) and a message-type field.
- **Correlation.** Replies can arrive in any order; put a sequence number in each
  request and match the reply to it (see [envelope-encryption.md](envelope-encryption.md)).
- **Reconnect and resume.** A dropped connection is silent until a send fails or a
  heartbeat times out. Add a ping/pong with a deadline, reconnect with backoff and
  jitter, and decide what happens to in-flight requests.
- **Backpressure.** `send()` does not block; `bufferedAmount` grows. Check it
  before sending large or frequent frames.
- **Auth on upgrade.** The browser `WebSocket` constructor cannot set headers.
  Authenticate with a cookie or a short-lived token, and validate the `Origin`
  header on the server: cookies ride along on cross-site upgrades.
- **Encryption.** `wss://` only. Add an application-level Envelope when the payload
  must stay sealed past TLS termination (a proxy or edge that terminates TLS can
  read everything inside it).
- **Load balancing.** Connections are long-lived; a deploy or a scale-in drops
  them all at once. Drain gracefully and expect a reconnect wave.

Use when both sides send unprompted at a high rate, or when latency per message
matters more than any of the conveniences above.

## Choosing, in order

1. Is there an existing transport in the repo? Extend it.
2. Are the callers third parties or the public? HTTP + JSON.
3. Are both ends services you own? gRPC.
4. Is one end a browser that calls typed RPCs? Connect-ES (gRPC-Web or Connect protocol).
5. Does the browser mostly listen? Server-Sent Events.
6. Do both sides talk unprompted, fast, in binary? WebSocket, with every item in its
   "leaves to you" list written before the first message ships.
