# Policy-neutral synthetic MCAP fixture

This directory provides a small deterministic input oracle for `M1-005`
contract work. It contains no real robot, person, site, video, audio, or
third-party fixture data. Every MCAP byte is produced by the repository's
standard-library generator.

## Artifacts

- `synthetic-two-channel.mcap` is an unchunked MCAP v0 file with one JSON
  Schema, two Channels, four interleaved Messages, a Data End record, and a
  Footer. It has no summary, indexes, compression, attachments, or available
  CRCs.
- `synthetic-two-channel.expected.json` is the expected raw-facts receipt. It
  binds the MCAP digest and byte size, generator digest, upstream source
  revision, record offsets, channel-definition order, physical message order,
  both nanosecond timestamps, sequences, topics, and raw payload bytes. Exact
  unsigned 64-bit nanoseconds are canonical decimal strings so stock JSON
  readers do not round them; the receipt carries an explicit list of those
  typed paths.
- `manifest.sha256` binds the MCAP and expected receipt by exact filename and
  SHA-256.
- `generate_synthetic_fixture.py` is the only writer for the three generated
  outputs above.

The receipt's SHA-256 is fixture-delivery integrity. It does not settle the
product spec's content-hash algorithm or hash scope.

The decimal-string encoding is likewise a fixture-receipt compatibility rule,
not a decision about M1-005 database persistence or public API representation.

## Provenance

The generator was authored from the official
[MCAP format specification](https://mcap.dev/spec),
[format registry](https://mcap.dev/spec/registry), and
[implementation notes](https://mcap.dev/spec/notes), accessed 2026-08-05. The
recorded upstream repository revision is
`95d0673564eac0b27fd9a8616083fdd47c4c2ec7`. No upstream conformance or sample
fixture bytes were copied.

MCAP's format facts used here are limited to magic bytes; little-endian record
framing; Header, Schema, Channel, Message, Data End, and Footer layouts; and the
well-known `json`/`jsonschema` encodings. The fixture's deliberately irregular
time/order values are Engram-authored synthetic data.

## License and redistribution

The fixture bytes, generator, expected receipt, and fixture contract tests are
original Engram-authored work licensed under the repository's Apache License
2.0. Use, modification, and redistribution are permitted subject to
[`LICENSE`](../../../LICENSE) and [`NOTICE`](../../../NOTICE), including
retaining applicable notices and marking modified files as required.

The MCAP file is mechanically generated from the original generator and
synthetic definitions. It contains no copied third-party source, sample,
conformance-fixture, robot, person, site, or other data bytes. MCAP's official
specification and repository are technical references only; their referenced
revision and source URLs do not change the origin or license of these Engram
artifacts.

## Generate and verify

Run from the repository root:

```bash
just mcap-fixtures
just mcap-fixtures-check
```

Generation is byte-idempotent. The independent test parser does not reuse the
generator's encoding functions. It rejects truncation, excessive record sizes
within the small fixture harness, and messages that reference unknown Channels;
it also proves that a shape-preserving payload mutation changes the content
identity.

The test parser's resource limits protect only the test process. They are not
M1-005 runtime defaults.

## Semantic exclusions

This fixture deliberately does not define:

- whether Engram selects `log_time` or `publish_time`;
- whether time or frame ranges are half-open or inclusive;
- whether a frame identifies a decoded frame, message, sequence, or other
  schema-defined unit;
- a stable local or S3 locator syntax;
- presigned URL persistence, refresh, or authorization behavior;
- privacy-routing policy; or
- the minimum product compatibility profile for MCAP.

Those choices remain open in
[`EMP-RFC PROPOSED-M1-005`](../../../docs/rfcs/proposed-m1-005-mcap-evidence-catalog.md).
Passing this fixture is not evidence that M1-005 is complete.
