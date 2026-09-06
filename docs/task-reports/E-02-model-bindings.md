# E-02/E-03 — local model-binding prerequisite (partial)

Prior integration: both independent review axes and the clean `094122a`
full/persistence gates pass; [integration report](E-03-parallel-integration.md).
Earlier pending-review/gate wording below records lane history, not the current
delivery state or full model/campaign acceptance.

The additive mixed-source-registry continuation below is a later bounded slice;
its full fixed-revision integration gate and independent review remain pending.

## Scope and source

Bounded maintainer-assigned parallel slice from
`6aa34c06640e638674c1fdc20dcae83a8dd12d3e`, not completion of campaign E-02,
E-03/C-02, canonical M4-001 or M4-007. Original campaign task requirements are
retained in `docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl`.
M4-001/M4-007 and their unfinished dependencies retain their existing status.
Implementation follows the approved bounded local seam and
[Draft RFC](../rfcs/proposed-local-model-binding.md).

## Implemented seam

Additive `HomewalkModelBinding` reuses canonical `ModelManifest`, closed bounded
Rust/Python consumers and pinned generated bindings. `LocalModelBindingStore`
registers exact signed HUMAN/SERVICE operator assertions atomically with an
append-once model/version→Event index. MODEL actors cannot self-register;
review/import grants do not become registrar authority. The registrar profile
is explicit, exact-byte pinned and immutable under tenant/site/purpose RLS.

The read-only public resolver and caller-transaction helper reopen exact
admitted assessment/batch/binding Events; recheck full original schema,
integrity/source receipts and current persisted policy; reject unattributed
legacy sources; verify immutable Actor/index fields and candidate/model
ID/version/artifact hashes. Returned canonical `ModelProvenance` retains
explicit prompt/input hashes. It creates no Claim, confidence, identity,
calibration, activation, grant, Belief or physical effect.

Only the new binding profile gives `ModelManifest.content_hash` the exact
Homewalk MODEL-artifact SHA-256 meaning. Nested manifest wire SHA-256 is
separately retained. Legacy model/projector-set hash, Skill domains, Event bytes,
source registries/routes and protocol baselines 1–11 remain unchanged.

## Tests and observed evidence

All synthetic fixtures are repository-authored; no real model keys, weights,
Homewalk captures, licenses or measured calibration are provisioned. Commands
use pinned managed tools, private target, `CARGO_BUILD_JOBS=2` and the trusted
root tool cache. Narrow observed results before the first signed checkpoint:

- Core public contract: initial RED unresolved module/type; capability-negative
  RED accepted an empty capability set; bounded schema RED lacked registration.
  Final `cargo test --locked -p engram-core --test model_binding_contract`: four
  PASS, including 17 independent shared golden/negative vectors.
- `cargo test --locked -p engram-hub --test model_bindings_postgres
  local_registrar_requires_explicit_role_and_closed_configuration -- --exact`:
  PASS (one), after the missing owner seam RED.
- `tests/site-ledger/postgres.sh
  model_binding_is_exact_immutable_and_cold_retryable_without_claims`: RED on
  absent registrar table, then PASS after migration 0032. Covers cold retry,
  explicit MODEL denial despite allowed signing key and conflicting artifact
  rollback with zero Claims.
- `tests/site-ledger/postgres.sh
  model_binding_resolves_exact_admitted_model_provenance_without_effects`:
  PASS after correcting comparison against the ledger's whole stored `Any`
  wrapper and explicitly aligning the synthetic MODEL artifact hash. Exercises
  current receipt/index/model correlation and corrupt-state denial.
- `python -m unittest discover -s tests/homewalk_demo -v`: 27 PASS, including
  two new consumer tests. Initial Python RED was missing decoder module.
- `cargo clippy --locked -p engram-hub --lib --test model_bindings_postgres
  -p engram-core --test model_binding_contract -- -D warnings`: PASS after
  documentation, readable test literals and function extraction cleanup.
- `tests/database_migrations.sh --update-snapshot`: PASS after extending the
  exact ACL test matrix for the two new tables. Observed schema version 32;
  fresh/rerun, populated upgrade, RLS/ACL/append-only and snapshot/catalog
  equivalence all pass. `db/schema.sql` is generated, not hand-authored.
- `cargo fmt --all` and targeted `ruff format`: PASS. Post-checkpoint full
  `just fmt` and `just lint` results are recorded below; integrated `just test`
  and independent two-axis review remain coordinated by the root lane.

Local development logs are in `/tmp/engram-model-bindings-evidence.53xkR1`.
Logs explicitly named `tail` omit startup output; no full-run archive is implied.
The root fixed-revision gate/report owns final archive, engineering-ledger and
GitHub integration evidence. No Homewalk-native/Swift/runtime acceptance follows.

### Post-checkpoint gate corrections

At signed `9aa4a751fc3b52bba11ed6ef81ab8072f816e918`, the full proto gate
passed: byte-idempotent pinned generation, descriptor/baseline binding,
immutable-base `6aa34c0` compatibility and all negative controls. Pre-commit
attempts correctly refused dirty generated outputs; one direct invocation
lacked `buf` until routed through the managed launcher.

`just fmt` passed with the instructed root `.venv/bin` on PATH (the initial
attempt omitted that prefix and lacked `clang-format`). It reformatted only the
new validator JSON; its exact consumer manifest hash was regenerated.
`just lint` then caught the schema metadata still reporting 31 at the first
checkpoint. The follow-up updates metadata and existing Rust/Python version
assertions to 32; six static version tests pass. The new model/policy activation
version lists remain empty. The corrected worktree's complete `just lint`
gate passes, including workspace Cargo check/clippy, strict documentation,
migration safety, static contracts, TypeScript and golden conformance checks.
`cargo test --locked -p engram-version --lib` also passes all 13 tests.
The full `just test` gate remains a root integration obligation, not inferred
from these checks.

Additional resolver negatives now bind valid assessment digests to changed
MODEL artifact version/hash, with explicit input/prompt provenance assertions.
Index corruption is restored before testing hidden current policy, so those
two denial checks are independent; canonical Event/admission/outbox/Claim
counts stay unchanged across all resolver reads. Both narrow PostgreSQL cases
pass after this extension (0.18 s registration, 0.64 s resolver); the extracted
resolver test helper was rerun successfully (0.63 s). Final clone-assignment
lint cleanup is covered by the passing complete lint gate.

### Independent review remediation

Review of fixed `d34f8d769b5e2c788a6f746aa3eb2e6b8cc8f2d4` identified
an inherited-isolation retry race and missing independent negative controls.
The public `register_exact` regression holds the model/version advisory lock,
observes both PostgreSQL waiters, then releases them. With REPEATABLE READ
as the connection default, the old implementation returned one success and
one denial; PostgreSQL logged `could not serialize access due to concurrent
update` at the canonical Event insert. An earlier harness attempt incorrectly
escaped the two-word isolation option and failed during connection setup; it
is retained separately and is not the behavioral RED.

The minimal fix explicitly selects READ COMMITTED for this owner-owned write
transaction. The advisory lock still serializes exact/conflicting model/version
registrations; statements after waiting now observe the preceding commit.
Both REPEATABLE READ and SERIALIZABLE connection defaults pass the two-waiter
test, returning equal historical receipts with two Events/admissions/outbox
rows total across the two scenarios and zero Claims. Caller-owned read
transactions, admission codecs, registry bytes and migration 0032 are unchanged.

Additional public-owner checks independently cover a SERVICE profile and signed
source with matching UUID backed by an immutable MODEL Actor (explicit denial,
no profile or Event); an otherwise-valid assessment admitted by the canonical
ledger but lacking Homewalk source attribution (denial, no adoption); and each
original schema/integrity/source receipt corrupted separately for assessment,
batch and binding. All nine receipt checks restore the exact original bytes
and verify successful resolution before proceeding. These existing guards pass
without weakening or replacing their implementation.

The concurrency regression passes in 0.29 s; added role and expanded resolver
checks pass in 0.12 s and 1.24 s respectively before formatting. The unchanged
Homewalk Python consumers pass all 27 tests with the root virtual environment;
an initial managed base-Python invocation lacked `google.protobuf` and is not
reported as a product failure. Narrow clippy requested extraction of the longer
assessment test helper; no assertion or case was removed. Final gate results
are recorded with the remediation evidence in
`/tmp/engram-model-binding-review-fixes.7SqSAD`.

Final remediation checks: `just fmt` and the complete `just lint` pass (including
workspace clippy). All four model-binding PostgreSQL cases pass after helper
extraction/formatting: exact cold retry 0.16 s, resolver 1.19 s, concurrent
restrictive defaults 0.28 s, immutable role 0.12 s. The core contract's four tests
and the non-database closed registrar configuration test also pass. Two new ignored PostgreSQL
cases are added to the existing harness; original cases remain present.
Integrated `just test`, fixed-revision evidence and follow-up independent review
remain the root lane's responsibility; no full campaign acceptance is claimed.

### Original source-profile compatibility continuation

From signed source-admission prerequisite
`c6ed6796856916d2125aab9223543571d6ea71cf` (merged locally as `2663095`),
the read-only model resolver now uses the shared full-original-schema-receipt
selector for retained assessment and batch Events. The separate one-entry
model-binding registry is unchanged. The existing current-policy, signature,
integrity/source receipt, immutable Actor/index and Homewalk MODEL attribution
checks all still run; no resolver path appends or adopts an Event.

The actual public PostgreSQL resolver test first failed on an original
five-entry batch paired with a nine-entry reviewed-source assessment:
`invalid retained model binding` (0.40 s). After the minimal selector reuse,
all four batch/assessment combinations (5/5, 5/9, 9/5, 9/9) pass through a
cold owner. Each new pair independently corrupts and restores the assessment's
and batch's original schema, integrity and source-policy receipts: 18 added
denial/restored-control checks. Canonical Event/admission/outbox/Claim counts
do not change on resolver reads; the existing unattributed legacy Event,
current-policy, index and model-provenance negatives remain in the same test.

Post-format rerun: all four model PostgreSQL cases pass (registration 0.19 s,
resolver 2.50 s, restrictive-default concurrency 0.28 s, immutable registrar
role 0.12 s). Narrow Hub library/model-test Clippy and all 30 unchanged Python
Homewalk consumers pass. Full `just fmt` passed, but also mechanically wrapped
one line in the root-owned source-v2 OpenAPI file. That unrelated formatting
change was restored byte-for-byte and reported to its owner for integrated
format/manifest refresh; this checkpoint does not claim that file was fixed.
The non-database closed registrar configuration case also passes. Complete
`just lint` was attempted and stopped at the inherited Hub fuzz check because
`services/hub/fuzz/Cargo.lock` requires an update under `--locked`; later lint
checks did not run. The root owner was notified rather than changing its lock
in this model-only slice. Full `just test` was not run here by coordination;
the root lane owns the combined fixed-revision gate.

Exact complete command streams are retained in
`/tmp/engram-model-composite-evidence.Qsn37v`; its README records commands,
hashes and remaining gates. The earlier missing-API compile result was setup,
not the behavioral RED above. Protocol bytes, descriptors, migration 0032,
source registration profiles and public v1 semantics are unchanged by this
continuation. No full E-02/E-03, model activation, native Homewalk, Claim or
projection acceptance is asserted.

## Files, compatibility and operations

Descriptor 0012, migration 0032, generated language outputs, validator/profile
documentation, immutable Hub owner and public tests are additive. Shared
`events.rs` changes are the E-05-owned current-policy comparison plus
visibility-only receipt-codec exports; codecs and append behavior are unchanged.
Exact ACL matrix, schema snapshot, mechanical module exports and harness cases
may overlap other parallel lanes and must be merged additively.

No new network registration route is enabled. Call the local Rust owner only
from trusted explicit operator composition with existing scoped Actor/key/source
records. Rollback disables that new composition and retains historical Events.

## Remaining work / non-acceptance

Integrate binding resolution with staged E-03 imports in the same transaction,
rechecking current controller/source grants, producer correlations, evidence,
consent, explicit calibration domain, identity distribution and review before
canonical PROPOSED Claims. Actual model registry activation, artifact/license
verification, qualified model/runtime inputs, complete Hub restart and Homewalk
interoperability remain separate. No task is marked accepted from this slice.
