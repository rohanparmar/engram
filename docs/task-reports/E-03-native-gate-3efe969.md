# E-03 native HTTP/MCAP prerequisite: fixed delivery gate

Implementation: `3efe9691bd0848f99db1f8853d0d029eab524277`.
Base: `4ecbcf09a7fcc758219ac9ba968ae8186dda0d64`; reviewed campaign checkpoint
`5a6ad1c13aa30cc39367006c5d66719e2ffc5211` is preserved.
This is a tested partial campaign checkpoint, not acceptance of E-03 or E-04.

## Delivered behavior and boundary

The explicitly constructed native HTTP router uses the existing v2 import POST
with the actual native owner, exact retained signed Events, current operational
capability and separately received current participant consent. It preserves
the old router and route inventory. Native MCAP members now open the actual
catalog selection, retain exact raw-object and selected-message bindings, and
recheck current source visibility/privacy/catalog policy at final effects.
Read work is charged before I/O. Missing originals/catalog remain retryable
where appropriate; corrupt or mismatched bytes cannot become a Belief.

The additive descriptor14 HUMAN assertion contract preserves explicitly present
finite confidence, including zero, without widening the original teaching or
five/nine-entry registries. Independent native AR/package vectors bind the
actual original artifact, parent, session, privacy and selected anchor/kind;
that pure consistency result is not an Entity mapping or authority grant.

The native owner still stops at **REVIEW_PENDING**. This revision does not
include the separate in-progress HUMAN assertion admission route, native binary
startup configuration, actual reviewed mapping effects or generic projection
downgrade guard. It has no complete reviewed Claim/validator/projection path.
The [requirement delta](../campaigns/persistent-memory/REQUIREMENT_DELTA_3efe969.md)
records individual implemented/tested/partial/blocked/not-run requirements.

## Exact fixed verification

All commands used the pinned repository toolchain through
`./scripts/mise.sh exec --`, in detached clean checkout
`/tmp/engram-3efe-fixed-gates.rWOjVr/checkout`. The receipt verifies the exact
implementation HEAD and empty complete Git status before and after every
command; no formatter or agent edited this checkout during the gate.

| Command | Result | Seconds | Exact log bytes | SHA-256 |
| --- | --- | ---: | ---: | --- |
| `just fmt` | PASS | 5.972 | 2068 | `7d77e70acbad3675ad07b42f43ca46124db0995ed51373d0d8501ab387b69378` |
| `just lint` | PASS | 141.448 | 26129 | `efd48e9969f629f1570a24fbc24aba92e952d6404cba33706d0a28f28bf71dbe` |
| `just test` | PASS | 2303.895 | 458295 | `332b0bb18124ba3c74ff7dd99ccbe04635894eeef073e4c84b751dcb7c8347aa` |
| `just memory-demo-persistence-test` | PASS, 7/7 | 90.553 | 202 | `fff99b78c00993ad6bfd020fbbdcea2ce06c0c89dfc8acd2e186028e1c6ef976` |

Full tests ran from 2026-09-07 23:18:03.876503 UTC to 23:56:27.802382 UTC.
They include **162 distinct actual PostgreSQL cases**, each with exactly its
named test passing and zero ignored; 90 Homewalk Python tests; 155 Inspector
JavaScript tests; Python/Rust/TypeScript/C++ Event conformance; and 256 property
histories, 1024 arrival replays and three regression fixtures. The retained
property result is PASS. These counts are not whole-campaign acceptance.

The [machine receipt](../campaigns/persistent-memory/evidence/3efe969.json)
retains exact argv, environment overrides, timestamps, status, byte counts,
hashes and review identities. The
[fixed output archive](../campaigns/persistent-memory/evidence/3efe969-fixed-gates.tar.gz)
is 92,090 bytes, SHA-256
`5b58e3856dbd9a901d1762d795128a9ee70c75ba3afa9c676edca5856d36729e`.
Its 20 extracted files were verified against the complete archive manifest;
only the reproducible source checkout and build caches are excluded.

### Skipped and unavailable checks

The ordinary Rust run prints 164 ignored cases. The exact inventory reconciles
162 against separately executed PostgreSQL passes in this same full log. Two
remain NOT_RUN: the external pinned original native example (unlicensed bytes
are not vendored) and the opt-in configured official Rerun CLI acceptance case.
The ordinary persistence run skips its opt-in case; the separate explicit
persistence command ran all seven cases without a skip.

Lint's AppendEvents OpenAPI command reported PyYAML unavailable and passed its
bounded fallback. The managed full test separately passed the runtime OpenAPI
conformance. CMake cached compiler probes, already-existing migration notices
and platform-lock update skips are retained verbatim, not counted as skipped
acceptance tests. Rust doc-tests are outside `--all-targets`; author evidence
records separate doc-test runs, not a clean-fixed doc-test result here.
Homewalk/Swift/actual native execution, device/model/scene/geometry qualification,
simulator/physical deployment and cross-repository acceptance are NOT_RUN.

## Review and retained failure

Independent Standards and Spec reviewers both reviewed fixed
`4ecbcf0...a82b3f6`, then independently reviewed the root-only readiness correction
`a82b3f6...3efe969`; all four reports have zero actionable findings in their
bounded scopes. The [joined report](E-03-native-joined.md) and machine receipt
retain the original exact reports and archives. Authors did not independently
certify their own production changes.

The original clean a82b3f6 full gate **failed** with exit 2 at PostgreSQL startup,
despite passing formatting/lint/persistence. The shared readiness probe observed
the Docker entrypoint's temporary Unix-socket server. The additive test-harness
fix requires the final loopback TCP server, matching the migration/native
harnesses. Its regression genuinely fails on both old probes and passes on all
four corrected probes. The original failed output, every author RED/GREEN/setup
attempt and subsequent independent review remain archived unchanged; the new
pass does not rewrite their results.

## Exact Homewalk handoff and preservation

[HOMEWALK_HANDOFF.json](../campaigns/persistent-memory/HOMEWALK_HANDOFF.json)
pins **3efe9691bd0848f99db1f8853d0d029eab524277**, descriptor14 (19 schemas),
211 canonical manifest entries plus six prior handoff-only dependencies:
**217 exact file identities**. Descriptor SHA-256:
`de2d6a22152b9f6f996cd31fcaa0e3647ad9b116cf3a7a13473126c5bd4283cd`.
Homewalk must verify this tuple and record its actual consuming revision and
outputs on its own machine. No Swift or cross-repository result is inferred
from Engram's fixtures or generated four-language bindings.

The ten original source files, source manifest, accepted migrations 0001–0036,
18 prior proto source files, C-01 reconciliation and canonical task statuses
remain unchanged. The older oversized consent archive remains byte-exact as
three ordered parts, with its original aggregate hash and Git blob preserved;
the secret scanner is unchanged. Delivery documentation commits after this
fixed revision are not a new full-test implementation revision.

## Publication verification

The documentation-only commit `4745d664c01362f98a273d1381fe0000d5e050b8`
passed clean post-commit documentation checks and a source/archive audit:
217 handoff hashes, 211 canonical entries, 154 generated identities, ten original
sources, 36 accepted migrations, 18 old proto files and 23 retained archives.
The two independent publication reviewers found zero actionable findings on
`5f53a52...4745d66`; neither repeated or claimed the implementation gate.
Their exact reports, diff and checks are retained in the
[publication evidence index](../campaigns/persistent-memory/evidence/3efe969-delivery.json).
Subsequent evidence-only archival does not change the tested implementation.

Publication follow-up: source inspection corrected two handoff-only Rust paths
to `engram_core::homewalk_native_material::observed_binding` and
`engram_hub::http::homewalk::router_with_native_import`. The actual public module
declarations and function are present at the pinned 3efe969 implementation.
No code, wire contract, file hash, prior review report or test result was changed.

A subsequent exact-version audit found and corrected the handoff's HUMAN payload
version to `engram.homewalk-human-teaching-assertion/v1`, matching the pinned Rust
and Python constants. This is distinct from the later admission-route contract.
The unchanged audit first failed on that one advertised version, then passed all
19 canonical version literals and the public module paths. Exact commands,
failure, pass and source diffs are retained in
[the semantic audit archive](../campaigns/persistent-memory/evidence/3efe969-handoff-semantics.tar.gz).
No implementation bytes, 217 file identities, original reviews or full-gate
results were changed; the publication reviews did not detect these metadata
errors. This correction does not claim another implementation gate.
