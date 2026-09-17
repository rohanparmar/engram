# SW-21 explicit construction and service collectors

Status: IN_PROGRESS; additive signed delivery plumbing, no canonical effect claim.

The existing odometry/joint/manipulation constructors retain their exact journal
identity domains, signatures, source sequence convention and accepted versions.
New explicit construction constructors use separate private journal domains and
checked source sequences `tick * 4 + ordinal`: odometry 0, joints 1, manipulation 2. This prevents same-tick modality identity collisions. Callers sharing one
source actor/boot must poll modalities in ordinal order, or use separately
registered sources. Ambient observations are never relabeled as correlated.

Construction manipulation accepts v3 and separately registered multi-mate v4
payloads with their matching Event schema. Journals retain original signed bytes
across polls/reopen and reject sequence or binding changes. Existing quotas,
no-follow private filesystem checks and canonical admission remain unchanged.

Observed RED: missing new mode/sequence seams. Two focused tests now pass, including
real signed-v4 journal write/reopen, wrong signed sequence refusal, incompatible
legacy journal reopen, schema selection and overflow. Library Clippy with warnings
denied passes. Exact diagnostic and final logs are compressed with hashes under
`tests/swarm/odometry/evidence/construction-collector/receipts.json`.

Checks used isolated `/tmp/engram-sw21-collector-target`, managed `cargo test -p
engram-inspector-api --lib construction_` and `cargo clippy -p engram-inspector-api
--lib -- -D warnings`. Base 65aba780 needed local explicit legacy BatteryExchange
rejection arms in the coordinator-owned bootstrap files to compile; those are
excluded from this commit and are already being handled upstream. The legacy
`swarm_native_odometry private::` target is blocked by its shared execution fixture
missing binding.service and the new operation match. That check is not claimed
passing. Actual paired/native/database integration and v6 service signing await
the independently owned service registry/owner integration. Root fmt/lint/test
and independent review remain coordinator-owned.

## Explicit v6 service delivery

`open_service` signs only `S1.battery-service` using observation.v6 and the new
`swarm-robot-observation-v6` registry, with its own journal domain and ordinal 3.
Four focused tests now pass, including actual v4 and v6 signed original journal
roundtrips, schema/sequence rejection and incompatible journal reopen. Library
Clippy with warnings denied passes after exact retained-accounting comparisons
were made bit-preserving in the shared service predicate (7479d99a).

Two existing legacy private-journal tests additionally pass after local mechanical
fixture compatibility edits: absent service field and explicit rejection of the
new operation in legacy fixture matches. Those shared fixture edits are excluded
from this collector commit. Their earlier compilation failures remain in evidence.
Service schema export prerequisite is canonical commit 463dcec6. The exact logs
and hashes are in `service-receipts.json`; this closes the earlier constructor
regression blocker but does not claim native/database canonical service acceptance.

## Atomic construction sampling

`NativeOdometryCollector::poll_batch` accepts all provisioned modality collectors
for one robot, takes one authenticated Observe cut, and retains/signs/admit Events
in increasing modality sequence. Pending exact originals are drained in sequence
before sampling. Windows retain caller order. This prevents separate polls from
admitting manipulation at tick T before odometry at the same tick. Callers must
consistently supply every provisioned modality for the robot. Legacy individual
poll behavior and journal identities remain unchanged.

Batch guards reject empty, duplicate, legacy, mismatched gateway and unknown robot
inputs. Missing service readings before first native service command produce no
Event; other missing sensors deny. No sample is relabeled or fabricated. Four
focused tests and strict inspector library Clippy pass; exact compressed logs are
in `batch-receipts.json`. These tests cover signed journals and batch validation,
not a native/database invocation of the complete batch method. That integration
evidence and full root gates remain pending with the coordinator.
