# E-02/E-03 — local model-binding prerequisite (partial)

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
