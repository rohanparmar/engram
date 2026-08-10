# MCAP adapter

This local candidate combines a deterministic contract fixture with a bounded
raw MCAP indexer. The `M1-005` implementation task remains `TODO`: this lane
does not write SQL, resolve object storage, or define an `EventEnvelope`,
evidence selector, frame range, or viewer contract.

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

## Dependencies

The candidate pins the official `mcap` Rust crate at `0.25.0` and uses its
CRC-validating reader, chunk decompression, and summary parser. Descriptor
traversal pins `rustix` `1.1.4`. Primary references:

- <https://github.com/foxglove/mcap/tree/releases/rust/v0.25.0/rust/mcap>
- <https://mcap.dev/spec>
- <https://github.com/bytecodealliance/rustix/tree/v1.1.4>
