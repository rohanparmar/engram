# Remaining C-02 creation seams

## Operation-contract continuation

The inventory below is historical at b322ccb. The subsequent C-02 continuation
adds typed operation families and success-reply/receipt consumers; see the current
[task delta](../../task-reports/C-02.md). Its offline vectors do not complete the
runtime work described in the owner column. Canonical procedure source registration,
runtime routes, C-03 qualification and actual Homewalk/Swift remain outstanding.
Do not read the historical “still needs” statements as a reason to recreate the
new `homewalk_operations.proto` contract or the preserved runtime foundations.

## Historical b322ccb source inventory

Engram source inventory at `b322ccb50b332d550abe4549a93bdec529d51fe0`.
This is a source map, not new contract acceptance. The maintainer's approval is
recorded; missing schemas are assigned creation work, not an approval blocker.
The immutable [C-02 task](sources/DEMO_TASKS.jsonl) and
[INTERFACES checklist](sources/INTERFACES.md) remain the requirements.

| Family | Existing owner to reuse | Required boundary and remaining work |
|---|---|---|
| World query / compile | `proto/engram/v1/memory.proto`; `services/projection-engine/src/rebuild_postgres/world_read.rs`; `crates/engram-query/src/time.rs` | Exact current/history/diff cuts and source selectors, bounded complete projection keys, action-time freshness and evidence lifecycle. The reader verifies persisted inputs/output; `read_at` is not a durable commit-final watermark. The old compiler uses microseconds and a narrower value model: add an explicit adapter, never silently truncate exact time or reinterpret token budgets as byte budgets. |
| Episodes | Canonical Decisions, reservations, ActionOutcomes and Commitments; `services/inspector-api/src/actions.rs` and `procedure_assessment_postgres.rs` | Read-only index over existing immutable records, with stable multi-action planner-session association added in E-09. Current per-proposal task IDs do not prove episode continuity. Retain separate termination/effect/late-assessment revisions; no posted success narrative or rewritten original Outcome. |
| Procedure candidate / validation / activation / applicability | `proto/engram/v1/skill_ir.proto`; `crates/engram-skill/src/lib.rs`; existing procedure tables | Canonical protobuf ProcedureVersion and runtime fixture Procedure are not wire-equivalent. Preserve existing v0 BLAKE3 source/binding recipes and define a registered mapping/subset. Binding checks body capabilities, not complete scene/current-world/policy qualification. Independent source-bound validation and separately scoped simulation activation remain required. |
| New simulator adapter | `crates/engram-decision/src/lib.rs`; `crates/engram-execution/src/process.rs`; Inspector execution reservations | New versioned adapter pins scene, runtime, robot-manifest content and profile in addition to the old execution target. Engram rechecks current Decision and constructs an authorized command; serialized Decision data is not a capability. Get/reconcile cannot start a new run. Preserve fixture-v4 protocol/digests and robot restrictions. Observations must become admitted Event/ordinal references, not private evaluator state. |

Across these families, reuse canonical Scope, exact timestamps, ScalarValue,
Claim/Belief and immutable source identities. A typed artifact reference must
name its registered kind/schema/revision and the owner's hash profile; the
generic ArtifactVersion type alone does not specify serialization, authority or
an executable locator. Public replies still need typed values, uncertainty,
status and evidence summaries, not opaque blobs as a second truth store.

The new import/review closed-wire profile is intentionally map-free. Do not
apply its decode/re-encode equality rule unchanged to canonical messages that
contain maps, Struct or richer wire semantics, and never apply it to old signed
Event relay. Keep import/review hashes and original Event ordering unchanged.

Each new family still needs independent Rust/Python request **and response**
goldens/negatives, immutable manifest identity and generated bindings. Exact
nanosecond cuts, incomplete target pins, unknown outcomes, cancellation/cursors,
changed idempotency content and mismatched candidate/validation bindings require
explicit cases. Existing runtime seams are reusable code, not Homewalk, Swift,
simulator qualification or full campaign acceptance.

Finish those Engram-owned contract outputs and C-03's conservative qualified
profiles before proceeding through E-02 admission → E-03 staged reviewed import
→ E-04 mappings → E-05 validators → E-06/E-07 integration → E-08 compilation.
Unavailable empirical qualification must remain unavailable, never replaced by
invented thresholds or a locally fabricated cross-repository pass.
