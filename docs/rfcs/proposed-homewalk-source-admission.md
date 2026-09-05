# E-02 local signed-source admission

Status: bounded implementation candidate, not an EMP release or production
policy activation. The maintainer's campaign approval is recorded in
`docs/campaigns/persistent-memory/APPROVALS.md`; original sources and canonical
task statuses remain unchanged. Existing Event admission RFCs take precedence.

## Decision and ownership

Use the existing exact-wire Event schema/signature/source-policy ledger and an
additive Homewalk boundary. Do not widen legacy robot/boot routes to admit
robotless sources, and do not put new HUMAN/MODEL registrations into that legacy
router. Capture reuses the real EvidenceObject triple; typed candidate and
review payloads use the C-02 descriptor 0010 and a separate bounded validator
manifest. A payload registration establishes shape, not source role or truth.

The trusted local composition pins tenant/site/operator/purpose/producer/privacy
and a simulation-only robot allowlist. Grant identity also binds all those
dimensions. Actor types come from immutable registered database actors:
CAPTURE=ADAPTER, HUMAN=HUMAN, MODEL=MODEL, BRIDGE=SERVICE, SIMULATOR=ROBOT.
The operator issues independent import/review/evidence-read/memory-read/simulator
bearers. Only HUMAN can obtain review, and only HUMAN/BRIDGE can obtain simulator
control. A MODEL import bearer cannot author a review or grant Authority.

At composition the Homewalk simulator allowlist must be disjoint from the
legacy Hub robot identity, so future simulator admission cannot escape its
grant checks through unchanged legacy routes. Generic simulator source ingestion
is currently closed even with an operational grant: E-13 must first bind exact
adapter execution and SIMULATED provenance durably. The new source registry
initially contained only capture, candidate and review; old robot registrations
are unchanged.

The additive ingestion continuation registers MODEL assessment and BRIDGE native
verification assertions with descriptor 0011 and a separate validator manifest.
BRIDGE is the existing immutable SERVICE actor role, not a caller-selected role
or a capture actor promoted to verifier. Only an operator-issued import grant
and an explicit active source-policy permission for that exact Event type can
admit either assertion. Old source snapshots do not acquire new Event permissions.
No new default actors, keys, grants or policy activation are installed. The old
descriptor-0010 and validator manifest hashes remain exact.

Both payloads use the existing bounded field preflight and the C-02 closed
consumers, including canonical probability mass and exact cross-document byte
identity. Their signatures prove authorship under the admitted source policy;
they do not prove the asserted native computation, actual model registration,
calibration, current consent, candidate binding or evidence availability. E-03
must resolve those owners before any downstream Claim stage. The new schemas
do not activate import v2 or change v1 import/review semantics.

Grants use 256 bits from native OS entropy, retain only domain-separated SHA-256
fingerprints, and expire after an integral 1 ms..24 h server-stamped interval.
Revocation is append-only and irreversible. Migration 0030 preserves old rows
and hashes, fixes actor/type foreign-key identity, forces RLS and denies readonly
access to grant metadata. No UPDATE/DELETE/TRUNCATE permission is granted.
The app-role database login is a trusted service boundary, never a client API.

Every append authenticates before interpreting body content and rechecks current
durable grant/actor/expiry/revocation under the same READ COMMITTED transaction
as Event/outbox admission. A transaction-scoped advisory lock on the fingerprint
serializes with revocation. Hash-prefix collision merely overserializes. Returned
authorization snapshots are not permits for later effects. Source-policy digest
and epoch retain the existing append-once local-candidate semantics.

A second current grant check follows potentially blocked Event/outbox writes
immediately before commit. Expiry at that final authorization boundary rolls
back all pending effects. It does not claim the wall-clock instant of disk fsync
is an action authorization instant or confer any later execution permission.

## Public and operator boundaries

`api/homewalk-sources-v1.openapi.yaml` defines opt-in binary sources/reviews
routes under `engram.homewalk-source-admission/v1`. Exact Event-ID/wire retry
uses the existing ledger; the JSON response contains no source payload or token.
No query, compression, arbitrary JSON or credential echo is accepted. Error
bodies are empty; responses are no-store. Signing/reconstruction from JSON is
not provided. Current integrity rules still reject unknown-bearing content at
signing/admission; lossless forwarding remains a separate unchanged capability.

The new local profile is independently pinned and must match the running Hub
scope. No ambient default enables it. It requires the existing explicit source
policy pin, rejecting fixture fallback. Profile files are bounded and opened
nonblocking/no-follow on supported Linux/macOS. The example has synthetic IDs
and an empty robot allowlist, not a populated source registry or capture proof.
Issuance/revocation are trusted Rust operator APIs; no unauthenticated issuance
route exists. Operator CLI/key provisioning and Homewalk consumers remain
separate integration work. No real identity or key is invented here.

## Consequences and evidence limits

Source acceptance is not evidence-object availability, reviewed-candidate
binding, Claim/identity validation, import completion, accepted Belief or action
permission. E-03/E-05 own those source-bound stages. General evidence consent
revocation/deletion is E-17, distinct from revoking an operational bearer. Read
and simulator capability classes exist but do not activate or retrofit their
downstream services by themselves. Actual Homewalk, device, model and simulator
qualification remain unrun.

Public-seam regressions were observed RED for registrations/store/append/router/
profile before implementation. Database tests cover role and scope mismatch,
kind separation, expiry, reconnect, idempotent revocation, exact retained signed
wire, unsupported schema, privacy/robot rejection, HTTP non-disclosure and a
controlled revocation-before-append race. Full final-revision gates/review are
tracked separately from these narrow results in `docs/task-reports/E-02.md`.
