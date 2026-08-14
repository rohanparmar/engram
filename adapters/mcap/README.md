# MCAP adapter

This local candidate combines a deterministic contract fixture with a bounded
raw MCAP indexer. The `M1-005` implementation task remains `TODO`: this lane
does not write SQL, resolve object storage, or define an `EventEnvelope`,
evidence selector, frame range, or viewer contract.

## Exact local projection seam

`projection::project_exact_messages` accepts an authenticated MCAP byte stream
and already-admitted physical message coordinates. It does not accept or expose
a path, object URI, topic/time query, or bearer capability. The caller must
authorize and derive every coordinate before crossing this seam; the adapter
does not infer neighboring messages or companion channels.

The output is a deterministic, uncompressed MCAP containing only the selected
messages in source encounter order and the schema/channel definitions required
to decode them. The adapter authenticates the source digest, matches every
coordinate against the bounded raw index, enforces explicit selection and
output-byte caps during serialization, then re-indexes and reads back the
derived bytes before returning them. Errors are value-free. The returned
adapter-local SHA-256 receipt is not Engram's unresolved authoritative content
hash.

This private Draft seam does not adopt any of the open M1-005 timestamp, range,
frame, locator, or privacy-policy choices. In particular, physical and
per-channel ordinals in its receipt remain source-local raw facts, not public
frame identifiers. It is suitable only after a separate capability, scope,
privacy, purpose, and exact-coordinate admission step.

The raw model preserves MCAP encounter order and both `log_time` and
`publish_time` as unsigned integer nanoseconds. Later M1-005 integration may map
these facts into the evidence core only after selector, privacy, URI, and
retention contracts are approved. `record_ordinal` is an MCAP parse-order fact,
not a public frame number. See the unaccepted
[MCAP evidence catalog semantics proposal](../../docs/rfcs/proposed-m1-005-mcap-evidence-catalog.md)
for the open decisions.

## Fixture commands

```bash
just mcap-fixtures        # regenerate committed synthetic outputs
just mcap-fixtures-check  # prove byte identity, shape, and corruption behavior
```

See [`fixtures/README.md`](fixtures/README.md) for provenance, exact artifacts,
and limitations.

## Local prototype lookup

Inspect every message with one exact MCAP `log_time` value:

```bash
./scripts/mise.sh exec -- cargo run --quiet --locked \
  -p engram-mcap-adapter --bin engram-mcap -- \
  lookup "$(pwd -P)/adapters/mcap/fixtures" \
  synthetic-two-channel.mcap 1700000000000000101
```

The fixture returns both matching messages in encounter order. This exact-value
prototype deliberately defines no range boundaries or tie-breaking authority.

## Indexer security boundary

- The configured root is the capability trust anchor. Every untrusted relative
  path component is opened descriptor-relative with `NOFOLLOW`; absolute paths,
  parent traversal, symlinks, and non-regular final objects fail closed.
- The regular file is opened once. A bounded read updates SHA-256 and builds the
  exact byte buffer parsed by the MCAP reader, so replacing the pathname after
  open cannot substitute different parsed bytes.
- File identity, size, modification time, and change time are compared before
  and after the read. An expected digest can additionally bind an earlier
  catalog receipt to the bytes indexed now.
- Caller-supplied file, record, chunk, decoded-byte, schema, channel, message,
  string, payload, and metadata budgets are checked before or while
  materializing output. The crate intentionally provides no production default
  while the M1 resource-policy decision remains open. Errors are typed reason
  codes and never contain paths, topics, metadata, payloads, hash values, or
  parser-controlled text.

The SHA-256 values here are adapter-local exact-byte integrity receipts. They do
not settle the open M1 decision about Engram's authoritative content-hash
algorithm or type. The caller must protect the allowlist root from untrusted
hard-link creation and must supply an expected receipt when binding a prior
observation. Windows is not supported by Engram's current development-platform
contract.

`read_indexed_file` is the narrow derived-artifact seam: it returns the exact
bounded bytes read through the admitted descriptor together with their parsed
index, while retaining no path. The Inspector uses that pair to upgrade a
signed catalog message ordinal into the full physical coordinate required by
`project_exact_messages`; it does not reopen the source with a generic path
read.

## Dependencies

The candidate pins the official `mcap` Rust crate at `0.25.0` and uses its
CRC-validating reader, chunk decompression, and summary parser. Descriptor
traversal pins `rustix` `1.1.4`. Primary references:

- <https://github.com/foxglove/mcap/tree/releases/rust/v0.25.0/rust/mcap>
- <https://mcap.dev/spec>
- <https://github.com/bytecodealliance/rustix/tree/v1.1.4>
