# The encrypted Envelope pattern

A single typed wrapper message carries every payload over the transport. It gives
you three things at once: a uniform frame to decode, a **sequence number** for
request/response correlation, and **encryption** that hides both the payload and
its message type from anyone on the wire.

## The protos

Two messages. Only `Envelope` is visible on the wire; everything that describes
the payload — its type and its sequence number — lives in `Sealed`, inside the
ciphertext.

```proto
syntax = "proto3";
package envelope.v1;

// Plaintext on the wire: nothing in it names or orders the payload.
message Envelope {
  bytes iv         = 1;   // 12-byte (96-bit) AES-GCM nonce, fresh per message
  bytes ciphertext = 2;   // AES-256-GCM(Sealed bytes); includes the 128-bit tag
}

// Encrypted: serialized, then sealed into Envelope.ciphertext.
message Sealed {
  uint64      sequence     = 1;   // monotonic; correlates a response to its request
  PayloadType payload_type = 2;   // which schema `payload` decodes with
  bytes       payload      = 3;   // toBinary(InnerSchema, inner)
}

enum PayloadType {
  PAYLOAD_TYPE_UNSPECIFIED = 0;
  PAYLOAD_TYPE_PING        = 1;
}
```

The inner message is itself a protobuf message: serialize it with
`toBinary(InnerSchema, inner)`, wrap it in `Sealed`, serialize that, encrypt, and
place the result in `ciphertext`. The recipient decrypts, decodes `Sealed`, then
picks the schema from `payload_type`. A `oneof` in `Sealed` instead of
`payload_type` + `bytes` works equally well.

**Plaintext header variant.** If a field must be readable before decryption (a key
id, a protocol version), keep it in `Envelope` and pass those header bytes as
AES-GCM `additionalData` so tampering fails decryption. AAD authenticates; it does
not hide. Anything in the header — a type, a sequence — is still visible to an
observer, so keep type metadata in `Sealed` unless the recipient genuinely needs
it first.

## Encrypt at the envelope (AES-256-GCM)

Use WebCrypto. GCM is authenticated — a tampered ciphertext fails to decrypt
rather than returning garbage.

```ts
import { create, toBinary, fromBinary } from "@bufbuild/protobuf";
import { EnvelopeSchema, SealedSchema, type PayloadType } from "./gen/envelope_pb";

async function seal(
  key: CryptoKey,
  sequence: bigint,
  payloadType: PayloadType,
  payload: Uint8Array,
): Promise<Uint8Array> {
  const sealed = toBinary(SealedSchema, create(SealedSchema, { sequence, payloadType, payload }));
  const iv = crypto.getRandomValues(new Uint8Array(12));          // FRESH 96-bit IV per message
  const ct = await crypto.subtle.encrypt({ name: "AES-GCM", iv }, key, sealed);
  return toBinary(EnvelopeSchema, create(EnvelopeSchema, { iv, ciphertext: new Uint8Array(ct) }));
}

async function open(key: CryptoKey, frame: Uint8Array) {
  const env = fromBinary(EnvelopeSchema, frame);
  const pt = await crypto.subtle.decrypt({ name: "AES-GCM", iv: env.iv }, key, env.ciphertext);
  return fromBinary(SealedSchema, new Uint8Array(pt));            // { sequence, payloadType, payload }
}
```

### The IV rule (do not get this wrong)

**Never reuse an (IV, key) pair.** GCM catastrophically fails on nonce reuse — an
attacker can recover the keystream and forge auth tags for that key. So:

- Exactly 12 random bytes from `crypto.getRandomValues`, generated for **every**
  message. A fixed or counter-from-zero IV in source is a critical bug.
- The IV is not secret — ship it in the envelope (`iv` field) next to the
  ciphertext. What must never repeat is the *pair*.
- Random 96-bit IVs are safe up to ~2^32 messages per key; past that, rotate the
  key. Prefer non-extractable `CryptoKey`s so XSS cannot read the raw bytes.

Full WebCrypto AES-GCM specifics, hashing, and key handling:
[encryption-patterns.md](encryption-patterns.md).

## Sequence numbers for correlation

Over a bidirectional stream (WebSocket), responses arrive out of order. A
monotonic `sequence` set by the sender lets the receiver match a reply to the
pending request. The receiver reads it after decrypting.

```ts
let seq = 0n;
type Pending = { resolve: (r: DecodedInner) => void; reject: (e: unknown) => void };
const pending = new Map<bigint, Pending>();

// A plain async function: a seal() or send() failure rejects the returned
// promise. Wrapping this in `new Promise(async (resolve) => …)` would swallow
// the rejection and leave the caller waiting forever.
async function request(type: PayloadType, payload: Uint8Array): Promise<DecodedInner> {
  const s = ++seq;
  const frame = await seal(key, s, type, payload);
  const reply = new Promise<DecodedInner>((resolve, reject) => {
    pending.set(s, { resolve, reject });
  });
  try {
    ws.send(frame);                                         // binary frame
  } catch (e) {
    pending.delete(s);
    throw e;
  }
  return reply;
}

ws.onmessage = async (e) => {
  let sealed;
  try {
    sealed = await open(key, new Uint8Array(e.data));
  } catch (err) {
    // A frame that fails to decrypt cannot be attributed to a request (its
    // sequence is inside the ciphertext). Fail every waiter rather than leave
    // them hanging, then decide whether the connection is still trustworthy.
    for (const p of pending.values()) p.reject(err);
    pending.clear();
    return;
  }
  const entry = pending.get(sealed.sequence);
  pending.delete(sealed.sequence);
  if (!entry) return;                                       // late or unknown reply
  try {
    entry.resolve(decodeInner(sealed.payloadType, sealed.payload));
  } catch (err) {
    entry.reject(err);
  }
};
```

Add a per-request timeout (reject and delete the entry) so a reply that never
arrives does not hold the promise open.

## Binary WebSocket frames

Set `ws.binaryType = "arraybuffer"` and send the `toBinary` output directly — a
binary frame, never `JSON.stringify` and never a text frame. `onmessage` yields an
`ArrayBuffer`; wrap it in `new Uint8Array(e.data)` before `fromBinary`. Use
`wss://` only: a plain `ws://` connection exposes the Envelope's framing and any
plaintext header to every hop. Reconnect, backpressure and auth on upgrade:
[transports.md](transports.md#websocket).
