# Homewalk fixture key-order gate repair

The full-workspace test gate repeatedly failed at
`homewalk_bounded_manifest::actual_bounded_artifact_endpoint_and_receipt_count_keep_legacy_ceiling`
with `ReceiptMismatch`. The user-authorized demo gate-repair slice fixes only
the test helper that constructs a synthetic receipt operation ID.

`serde_json/preserve_order` is enabled by the workspace's Cedar dependency.
The helper serialized insertion order (`version`, `manifest_sha256`, `inputs`),
while the native receipt contract requires sorted compact JSON. Production
`homewalk_native_json` already sorts object keys correctly. The helper now
calls `Value::sort_all_objects()` before hashing, including nested input pins.
This uses the existing library operation and leaves every production decoder,
fixture JSON byte, input pin, privacy check and collection bound unchanged.

The governing contract is `specs/homewalk-demo/v1/native-manifest.md`, “Native
hash and representation profile”: receipt self-hashing and the operation ID
bind their exact native preimages. The existing endpoint test still accepts
legacy 4,096 / bounded 32,768 artifacts and rejects one beyond each ceiling;
its changed-count receipt negative remains.

## Observed verification

- Unchanged test linked to the actual workspace-built libraries: RED at the
  original line 233, `ReceiptMismatch`, 0.84 seconds.
- A temporary-copy experiment with only explicit sorting: seven tests pass,
  one explicit original-export test ignored, 1.46 seconds.
- Final changed source compiled directly with the workspace Rust 2021 edition
  against the same pinned libraries: seven tests pass, zero fail, one explicit
  original-export test ignored, 1.39 seconds.
- Rustfmt with the workspace edition and `git diff --check`: PASS. An initial
  direct Rustfmt invocation incorrectly selected edition 2024 and reported
  only import-order differences; it made no edits.

The direct `rustc --test` reproducer reused the compiled production libraries
and their observed `preserve_order` feature set so it did not rebuild or modify
the binary used by the concurrent native construction run. Library hashes,
feature provenance, exact RED/GREEN logs and source hash are retained under
`tests/swarm/full_material/evidence/homewalk-fixture-order/receipt.json`.
Root `just fmt`, `just lint` and `just test` remain the integration owner's
required checks; this narrow result does not claim a full-root pass, empirical
Homewalk acceptance, or construction acceptance. Independent fixed Spec and
Standards reviews are requested before integration.

## Owning manifest refresh

The first integrated full-root run on clean `df0b5e53` failed after 213.160
seconds: the 250-case Homewalk suite had one stale source-pin failure in
`test_c02_contract` (108.897 test seconds). The changed bounded-manifest test
helper was included in the Homewalk source inventory, whose receipt still
held its prior hash. This is an omitted compatibility receipt update in the
fixture repair; the failed run is retained without a root-pass claim.

The owning `tests/homewalk_demo/generate_manifest.py --write` refreshed exactly
one entry in `specs/homewalk-demo/v1/manifest.json`: the changed test source
now has SHA-256 `b142e044eec55527e70826640e67b4cd3b28801e38f0e9ccdf4b3c934c4d543e`.
All other entries and manifest metadata are unchanged. The actual targeted
contract check passed after regeneration. The complete failed root log, exact
commands and targeted result are archived beside the earlier RED/GREEN packet.
The corrected full-root rerun remains required; no production behavior,
immutable input fixture, schema, policy or validation rule changed.
