# E-02/E-03/E-04/E-05 — parallel prerequisite integration

## Scope and fixed sources

Maintainer-authorized parallel implementation continues from reviewed main
`6aa34c06640e638674c1fdc20dcae83a8dd12d3e`, preserving the original
`5a6ad1c13aa30cc39367006c5d66719e2ffc5211` foundations. This report records
integration of bounded prerequisites, not acceptance of complete campaign tasks.
The immutable source bundle and its original C-01 requirement reconciliation
remain unchanged. Exact campaign requirements remain in
`docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl`.

| Lane | Fixed source | Implemented and narrowly tested | Still partial or not run |
| --- | --- | --- | --- |
| E-02 model binding | `d279932a11b4a762740f3d98ab2479d1065dbb94` | Closed additive contract, explicit local registrar, immutable signed model/version binding, exact current-policy provenance resolver, concurrent retry | No model activation, artifact/license/calibration qualification or staged Claim integration |
| E-04 identity | `74a9cf58d7b9d2298f011c320cc87d3b52122f5b` | Whole canonical Entity/hypothesis and resolution/reversal bodies compose in caller-owned transactions; rollback, commit, retry and lineage tests | External candidate/anchor mapping and reviewed source/model composition remain unimplemented |
| E-05 review/source | `eb56ac3c9b28567f3d9bfd5f68e45490f5a3c76a` | Exact all-or-none candidate/review/assessment/native-assertion correlation and retained signed source resolution, including all native-document ordinals | Native execution, current consent and geometric/model/teaching qualification do not follow from correlation; no Claim or projection write |

The [model-binding report](E-02-model-bindings.md), [identity report](E-04.md)
and [source-review report](E-05.md) retain the precise acceptance boundaries,
test-first failures and development outputs. E-03 journal/source-byte stages,
E-06 world profiles and E-07 scoped temporal readers are not rewritten.

## Standards

Independent review at the model-binding fixed source closed both prior P2
groups: explicit READ COMMITTED prevents exact-retry serialization failures
under restrictive connection defaults, and independent role/legacy attribution/
nine receipt-corruption controls now have restored positive controls. No new
actionable standards finding or heuristic smell was reported. E-04's fixed
source also passed independent Standards review with zero actionable findings.

E-05's pre-remediation and fixed `eb56ac3` follow-up Standards reviews reported
zero actionable findings. Its separate Spec finding and subsequent review are
recorded below. These are read-only code/evidence reviews, not new executions
of the tests by reviewers.

## Spec

Independent model-binding and E-04 reviews reported zero actionable findings
within their declared bounded scope. Both explicitly exclude complete campaign
and canonical M4 acceptance. Model proposals still cannot create authority.

E-05 Spec review found one actual selector-consistency defect at `74076dc`:
the retained source owner checked import member ordinals but not every signed
native-document ordinal. A validly re-signed native assertion could therefore
name a document ordinal absent from the retained source Event. The signed
`eb56ac3` fix extends the existing ordinal loop to every native-document
selection. The public-owner regression preserves valid signatures and pure
correlation, reproduces the false success, then denies all ten independently
changed document roles with the fix. Four PostgreSQL cases, formatting and
lint pass in that lane. The independent fixed-source Spec follow-up closed the
P2 finding with zero new findings. Both reviewers verified all six retained
remediation log hashes. All three lanes now have zero open findings on each
review axis; coordinator conflict-resolution review remains a separate check.

## Integration and verification boundary

The coordinator preserved both sides of additive module-export, PostgreSQL
harness and append-only ledger conflicts. Complete owner bodies and existing
test cases remain present. The shared current-policy Event helper exists once;
receipt codec changes only expose existing encoders within the crate. Generated
bindings come from the model lane's canonical descriptor 0012 generation; no
generated source was hand-edited. The consumer manifest was mechanically
regenerated after combining changes. Migration 0032 follows existing 0031;
there is no speculative 0033 mapping schema in this checkpoint.

At clean `d1caa107cd4c7ca8a5dbde32251fce7a47370eb3`, before the model merge,
core review9, Python25, E-04 PostgreSQL3 and retained-source PostgreSQL1 passed.
Exact runner, outputs and clean-before/after receipt are retained in
`/tmp/engram-parallel-integration-narrow.vHDdzJ`. That receipt is explicitly
narrow-only and is not evidence for the later combined implementation.

The final integrated implementation requires a new clean fixed-revision run of
the narrow changed-surface tests, `just fmt`, `just lint`, `just test` and the
explicit persistence integration. Its receipt, exact archived outputs, skipped
checks and final Homewalk consumer tuple will be attached after those commands
actually finish. Main stays at the last fully gated revision until then.

## Remaining campaign sequence

Resolve and compose these prerequisites into E-03's reviewed import stages;
complete E-04's producer/session-scoped external mappings; add E-05's actual
source-bound qualification and validators; connect E-06/E-07; then implement
E-08 freshness-aware compilation and the downstream campaign tasks. No source
assertion, pure fixture or working prerequisite is a complete task acceptance.
Homewalk's actual Swift/bridge, native capture, calibrated models, qualified
scene/clock/frame inputs, simulator and cross-repository acceptance remain
NOT_RUN here. Canonical task statuses are unchanged.

## Clean fixed integration gate and delivery

At clean `094122a57bf0f542dd22ab4647af7afd664ccc27`, all thirteen commands
passed with unchanged HEAD and no tracked or untracked changes before/after
each command. Narrow E-02, E-03, E-04, core review/model/ingest, registrar
configuration and Python27 checks pass; `just fmt`, `just lint`, `just test`
and explicit `just memory-demo-persistence-test` all pass. Full tests executed
73 named PostgreSQL scenarios, four-language conformance and the 256-case
property smoke. Persistence ran seven tests in 28.308 seconds.

The [exact receipt](../campaigns/persistent-memory/evidence/094122a.json)
indexes the 16-member full-output archive and a separate development archive
preserving original lane RED/GREEN and setup failures. The coordinator verified
all thirteen log hashes/sizes, clean receipts, 73 named PostgreSQL successes,
46 Homewalk consumer hashes and the descriptor12/17-file source tree. The
ordinary Cargo suite ignored 74; 73 separately passed in the PostgreSQL harness.
Official Rerun 0.36.0 remains NOT_RUN. Four toolchain platform entries were skipped;
lint used bounded AppendEvents checking without PyYAML, while managed runtime
checks passed. The routine persistence skip is covered by the explicit run.
The original E-05 shell wrapper is still absent; its actual core and retained
source PostgreSQL tests ran by the recorded direct commands. Full E-05 acceptance
is not implied.

Both independent integration review axes reported zero findings at this fixed
revision. Delivery Standards verified all consumer hashes and archive guards;
delivery Spec's P3 ambiguous request-domain label was clarified with explicit
v1/v2 domains while preserving the old v1-only alias. It then reported zero
remaining findings. No wire contract changed. Post-gate edits affect delivery
documentation/evidence only; they are not a different tested implementation.

The [24-row requirement delta](../campaigns/persistent-memory/REQUIREMENT_DELTA_094122a.md)
separates implemented/tested prerequisites, remaining code and NOT_RUN acceptance
without changing C-01's original reconciliation or canonical statuses. Its audit
was written while the gate was running; this section and the exact receipt
supersede that timing note, not its uncompleted acceptance boundaries. Later work
must not cite this gate as verification of a newer implementation revision.

Post-gate delivery formatting, documentation build, archive/source audit and
the exact non-documentation diff check all pass. Their commands, outputs and
receipt are retained in the separate delivery-checks archive indexed by the
same evidence JSON. No implementation change followed the clean fixed gate.
