# Golden event fixtures

These files implement the frozen `engram-golden-event-v1` profile
documented in [the draft golden EventEnvelope profile](../../docs/protocol/golden-event.md).

- `golden_event.pb` is the 901-byte signed Protobuf fixture.
- `golden_event.content.pb` is the exact 757-byte canonical hash content.
- `golden_event.json` is its ProtoJSON semantic companion.
- `golden_event.semantic.txt` is the language-neutral comparison projection.
- `golden_event.public-test-key.json` contains a clearly labelled public RFC
  8032 test vector, never a credential.
- `golden_event.negative.json` binds every negative wire fixture to its expected
  error class.
- `golden_event_nonfinite_region3d.pb` is a 912-byte, correctly rehashed and
  resigned negative with `EvidenceReference.region_3d.min_x_m = NaN`.
- `manifest.sha256` binds every generated fixture file by name and SHA-256.

Regenerate with `just golden-fixtures`; prove regeneration is byte-identical
with `just golden-fixtures-check`. Do not edit binary fixtures or the manifest
by hand.
