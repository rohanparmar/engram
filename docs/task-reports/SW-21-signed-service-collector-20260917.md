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
