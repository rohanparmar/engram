# SW-29 native coordinator generation barrier — 2026-09-18

This is a bounded component of SW-29 and INTERFACES sections 6–8, under the
user-assigned full-demo objective. It does not complete supervisor replacement,
canonical coordinator recovery, API integration, or whole-stack restore.

The native host now accepts a private authenticated operator-only generation
transition. BEGIN durably closes new dispatch and revokes unaccepted old grants.
Accepted effects retain their original execution IDs, controls and monotonic
lease deadlines. ACTIVATE requires the complete, sorted set of accepted IDs,
latest report cursors and exact report hashes from the same native owner. Missing
or changed reports and missing terminal checkpoints keep dispatch closed. The
trusted coordinator must first reconcile those reports into canonical history;
the native host does not certify that database operation itself.

Configuration, physical bounds, source profile, policy hash and native boot are
unchanged. A new generation requires a new grant. Retrying an accepted old command
only returns retained history; it cannot revive a deadline or submit controls.
Transition IDs bind the original operator and request. Exact retries return the
current durable state, including a later pending transition, without rolling it
back. On a new native boot, only exact prior BEGIN reads are supported: the
retained journal does not constitute a restored World and cannot authorize
activation or fresh initialization over retained effects.

The protobuf addition belongs to the unreleased private demo namespace. Draft
baseline 45 is additive; all four language bindings were regenerated using the
pinned generator. No generated file was manually edited. The native cut source
identity and private manifest include the generation authority state. This is
not a released EMP version or a claim of compatibility with previous-source
native cuts.

Four authenticated native-process cases passed in 19.541 test seconds / 19.727
wrapper seconds on the recorded dirty implementation source. They exercise old
unaccepted grant fencing, complete/current reconciliation, new-generation
admission, original accepted-command deadline expiry, missing checkpoint refusal,
and a real SIGKILL followed by durable pending-state discovery. Earlier generated-
code setup failure, behavior REDs, and a cold-initialization fixture connection
failure are retained. The fixture now opens driver sockets after initialization;
no product timeout changed. A fifth malformed-transition case and complete
gateway regression are pending on the final fixed source.

Required root formatting, lint, full repository test, pinned proto compatibility
and two independent review axes will be recorded below as they finish. The first
proto check correctly rejected a wrongly constructed source receipt; the second
reached its generated-tree cleanliness guard while generated changes were still
uncommitted. Neither is claimed as a passing gate.

There are no provider calls, operative policy changes or LIVE runs in this slice.
Full LIVE acceptance remains 0/3 and held-out acceptance 0/5. The unchanged
1800-second cumulative budget and previous exact candidate approval do not
activate this code or authorize a new candidate.

## Fixed implementation checks and reviews

At clean `c7e50421`, all 25 authenticated/native gateway regression tests passed
in 85.754 seconds (86.142 wrapper seconds), including all five new transition
cases. The fixed-source protocol gate passed in 20.922 seconds, including pinned
generator idempotence, additive compatibility and negative controls. Public logs,
exact wrapper receipts and source hashes are under
`tests/swarm/gateway/evidence/generation-barrier/`. Each complete log was scanned
with the unchanged repository secret rules before lossless compression.

### Standards review

Independent review of `83674897...c7e50421` found no hard violation or actionable
baseline smell. It checked operator/actor binding, atomic durable transitions,
accepted execution deadlines, missing-cut refusal, retained read-only retries,
source closure, DCO, all 187 generated manifest hashes, and draft baseline 45.
Its acceptance boundary excludes canonical runtime integration and full restore.
The review did not rerun tests; the final results above were recorded afterward.

### Spec review

Independent review of the same fixed range found no blocker in this bounded
SW-29 component against INTERFACES sections 6–8. The BEGIN barrier closes fresh
dispatch before changing authority; ACTIVATE compares all current accepted IDs
and exact report references. Original accepted work keeps its remaining lease.
A native reboot does not fabricate a restored World. Canonical report ingestion,
actual coordinator orchestration and whole-stack restore remain separate work.

The initial root lint passed compilation and static checks but failed migration
history because shared `origin/main` had advanced beyond this frozen branch.
The migration wrapper deliberately resolves that ref directly, so environment
base pins do not isolate it. A separate clone pins the accepted baseline ref;
its first attempt refused untrusted mise configuration, then the exact checked-in
configuration was trusted and the gate rerun. These are retained setup/gate
failures, not passing checks. No migration or migration guard was changed.

The integration branch merges main through PR #269 and includes the independently
reviewed bounded-cut storage slice `e2048425...2bab202a`. Its shared reader is used
by the barrier's checkpoint validation. Both `proximity.py` and
`gateway_generation.py` remain in the source identity. Combined native regression
and final root gates are pending below; earlier component results are not
relabeled as combined qualification.

## Combined qualification checkpoint

At clean `4157483d`, all 30 native gateway cases passed in 87.750 seconds
(88.136 wrapper seconds). This includes five compressed-cut cases, all five
new generation cases and existing native transport/checkpoint regressions.
Root formatting passed in 7.528 seconds without changing tracked bytes. Root lint
passed in 70.244 seconds. The earlier isolated component lint also passed in
140.130 seconds. The full root test failed on that same clean source after 213.600 seconds in
an independent clone with accepted `origin/main` pinned to `e4a47447`. The
Homewalk contract manifest still referenced the previous generated manifest
and draft-baseline inventory hashes. This is a compatibility receipt omission
from this protobuf change, not an unrelated test failure.

Combined Spec review of `e4a47447...4157483d` found no new blocker. It verified
that generation reconciliation uses the strict shared cut reader, that faults
still block ACTIVATE, and that both new source identity entries and the complete
authority snapshot remain. The generation helper is byte-identical to reviewed
`c7e50421`; the merge preserves both previously reviewed behaviors and limits.

Repository formatting changed only the layout of the storage throughput JSON.
Parsed values are identical. Its original bytes and pre-format receipt are
retained as separate gzip artifacts; the current receipt records both hashes.
All archived generation and storage entries were checked again after formatting.

The separate root-checkpoint evidence packet preserves the actual broader runs:
PR #266's merged source failed the existing Homewalk bounded-artifact receipt
assertion (`ReceiptMismatch`); two service-restart attempts failed moving proto
and DCO comparisons, and the later service/sensor runs failed a moving migration
baseline. Those are actual failures, with commands, source IDs, durations and
full public logs retained. No Homewalk implementation, migration guard, secret
rule, timeout or accepted baseline was weakened to obtain a green label.

Combined Standards review of `e4a47447...4157483d` found no new blocker or
smell. It verified the unchanged generation helper, shared bounded reader,
retained source identity entries, all 48 generation receipt entries and all 13
storage entries including pre-format originals. It kept full-root and runtime
acceptance pending and did not repeat tests.

At clean `49314dc0`, the additional test of both components together passed in
2.665 seconds: a valid full-v6 compressed terminal cut permits generation 1→2;
renaming that exact owned cut after BEGIN of 2→3 refuses ACTIVATE with
CHECKPOINT_UNAVAILABLE and dispatch_fault. Existing UNKNOWN/fresh-authority
refusal assertions remain. Runtime code is unchanged from `4157483d`. Both
independent review axes cleared the 29-line test delta. The first command used
a nonexistent test class and failed discovery; its log is retained separately
from the passing exact selection. Final formatting passed in 7.023 seconds.

The owning `tests/homewalk_demo/generate_manifest.py --write` generator refreshed
exactly those two hash entries. The previously failing contract-manifest test
then passed (0.091 wrapper seconds). No Homewalk code, assertion or acceptance
status changed. A full-root rerun on the corrected fixed source follows.

The separately reviewed Homewalk bounded-manifest test fixture correction is
now included at `90c460da` (cherry-pick of `60f2726e`). Workspace feature
unification enables insertion-preserving JSON maps; the test now explicitly
sorts its synthetic request identity before hashing, matching the existing
production canonicalization contract. Production code and assertions are
unchanged. The owning generator refreshed exactly the changed test-file hash
(`74dc837b` to `b142e044`). Both independent review axes cleared the original
fixture correction; the final combined source still requires root validation.
The ongoing `38ef76c7` full-root run remains attributed to its original source.

## Completed broad-gate failures retained

The isolated clean `38ef76c7` full-root run has now finished: exit 101 after
3788.767 seconds. The earlier clean `83674897` verified-stage checkpoint run
also finished with exit 101 after 3397.595 seconds. Both reached
`homewalk_bounded_manifest` and failed
`actual_bounded_artifact_endpoint_and_receipt_count_keep_legacy_ceiling` with
`ReceiptMismatch`; that test executable reported six passed, one failed and
one explicitly ignored original-export qualification. Neither run is a root
pass, and neither is evidence for the later fixture correction.

Both complete original logs and runner metadata are retained under
`tests/swarm/gateway/evidence/generation-root-closeout/receipt.json` with four
verified compressed/raw SHA-256 and length pairs. The unchanged secret scanner
checked every log and metadata payload before compression. No physical,
protocol, dependency or test assertion changes accompany this evidence update.

The independent `eg-release-qa` full-root run at `d377d8c7` remains pending.
Its startup metadata records a working-tree flag, which is preserved in the
runner record; this report does not relabel it as a clean-source pass. The
reviewed canonical-order fixture and owning source-pin correction remain
separate from a completed corrected full-root qualification. Runtime/canonical
orchestration, World restore and full mission acceptance are still outside this
native component's acceptance claim.
