# Local database provisioning — partial SW-13/SW-33

The trusted Rust entry point is
`engram_hub::mission::local_database::provision_json(&[u8])`.
It accepts at most 65,536 private UTF-8 JSON bytes with exactly
`schema_version: "engram.swarm-demo/local-database.v1"`, `setup_url`,
`database_url`, and `reserved_consent_url`. Each DSN is bounded to 8,192 bytes;
all three must identify the same explicit numeric loopback TCP endpoint and
database, with distinct safe role names. The two runtime passwords must also
differ after the pinned SCRAM normalization. Retain and retry the exact input
bytes, including whitespace. The three-field public receipt contains only its
schema tag, `PROVISIONED`, and the retained UUIDv7 provisioning ID.

This is a standalone Engram operator seam over migration 0042's existing private
login-pair audit. It shares that audit's advisory lock and validates the unchanged
`homewalk_runtime_logins_valid(true)` catalog contract before and after the
atomic role/membership/audit transaction. Existing unaudited roles are refused;
there is no adoption, password rotation, schema change, or health-check bypass.
The reserved `engram_consent_receiver` login satisfies that existing two-member
audit contract and is not started or exposed to models. No Homewalk runtime
module is imported, invoked, or modified. Source policy, mission authority,
consent behavior and operative policy approval are unaffected.

Only an authenticated direct superuser can provision. The helper uses the
already locked `postgres-protocol` 0.6.12 SCRAM generator, with local random salts;
plaintext passwords never enter SQL. It disables built-in query/parameter logging
before beginning the sensitive transaction. The operator must control the local
cluster and any additional audit extensions. After commit it requires each
runtime login to reject the other's password with PostgreSQL `INVALID_PASSWORD`,
then checks both correct credentials, observed endpoint identity, exact capability
separation and the current private audit again. Post-commit authentication,
connection, timeout or output uncertainty returns `OutcomeUnknown`; retry the
original bytes. The operation has a 30-second deadline and owns its connection
tasks. Cancellation aborts those tasks; a blocked PostgreSQL backend may remain
until the configured three-second lock timeout observes the disconnected client.

The actual public API test uses the unchanged owned mission PostgreSQL harness,
with only its known synthetic `swarm_test` role removed before this isolated
qualification. All 49 migration bodies are applied; this harness does not populate
canonical migration-history receipts, so it does not prove the complete
`db-health` migration inventory. Tests cover a non-superuser denial, refusal to
adopt an existing role, an audit-insert failure rolling back both new roles,
concurrent exact retries retaining one receipt, changed-byte conflict, private
audit read denial, real password/capability separation, current catalog tampering,
and cancellation of a real blocked database connection. A separate input test
rejects malformed, duplicate, oversized, remote, ambiguous, mismatched,
privileged-role and normalization-equivalent credential inputs.

Commands and exact source preimages are retained in the
[review packet](evidence/local-database-review-20260917.tar.gz).
The initial stale cached-image refusal, actual unimplemented API red, Clippy
failure and two test-only cancellation-observation failures remain in the packet.
The cancellation probe clears PostgreSQL's transaction statistics snapshot and
allows five seconds for the configured three-second backend lock timeout;
owned Rust task shutdown must complete within one second.

Production CLI wiring, persistent setup/cold restart, full canonical database
health, independent review, and integrated root gates remain coordinator-owned.
No model, native world, browser, operative policy activation, external Homewalk,
or full G1 acceptance is claimed by these tests.

Final fixed-source qualification: two public-seam tests passed in 4.09 seconds
(13.821 seconds including compile, all migration bodies and owned cleanup).
Scoped Clippy passed in 4.186 seconds; Rust formatting, Ruff and diff checks pass.
The packet SHA-256 is `5d75d88eefce61055b4ce25f4014ab15b1e816861e122bc8942e79abc5034967`;
it contains 892 hashed payloads plus the manifest and six fixed source hashes.
