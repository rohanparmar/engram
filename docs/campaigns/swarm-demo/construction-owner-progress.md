# Construction owner integration

This is an unactivated development checkpoint for SW-15/SW-16, bound to the
additive v5 construction profile. It admits the original two-arm panel grasp,
explicit loaded transport, and exact ordered multi-mate support sets. Both
workers require current manifests and an admitted peer consent Event. Atomic
resource reservations and replay retain both robot exclusions through UNKNOWN;
shared part custody records both holders and carry completion retains HELD.

Read-only task context exposes the frozen stage request, progress, execution,
participant revisions and current consent only to the primary, exact partner or
supervisor. Intermediate stages do not complete the original CAD parent.

The paired verifier requires a continuous overlapping interval of both signed
manipulation streams; loaded transport additionally requires actual stopped
odometry at the frozen formation target. Missing, expired, mismatched-part or
lost-grasp evidence cannot qualify. The multi-mate v4 observation retains raw
zero force at an unloaded redundant latch and requires every declared latch
active, bound, aligned, stopped and observed, plus positive aggregate measured
support. This follows source-v1 SIMULATION_AND_SERVICE.md section3: contact and
dwell precede latch activation; release requires stable support for two seconds.
Legacy single-mate v3 thresholds are unchanged.

Observed checks: five public profile admission tests passed, including the
previously red cooperative-admission seam; two verifier tests passed with
missing-peer, gap, binding, force, part-pose, freshness, missing-mate, inactive
latch and zero-total-support negatives. Hub and inspector tests compile; focused
Clippy with all test targets and `-D warnings` passed. `cargo fmt --all` passed.
Actual paired canonical/native acceptance, root `just fmt/lint/test`, and the
independent fixed-point review remain pending. This checkpoint does not qualify
the complete demo, battery service, CAD final inspection or LIVE execution.


## Full-profile owner checkpoint (2026-09-17 UTC)

Added explicit execution-profile/command/history v6 with distinct composed and
service decision identities. Per-operation admission retains 10-second navigation
and lift, adds explicitly qualified manipulation wall time up to 180 seconds with
unchanged 30000 simulation ticks, and standalone battery service up to 600 seconds
wall / 100000 ticks. Older v1-v5 caps and registrations remain selected separately.
Single commands retain primary participant fencing; battery service requires the
current C1 participant consent and atomic S1/C1 resources. New floor support admits
only the six named original base targets. Ancillary navigation/service have no
construction requirement credit; frozen ancillary dependency graphs are bounded
and included in plan-history v2. Public context exposes only exact frozen peer
consent bindings and current peer revisions from the same transaction cut.

Observed checks: cargo check -p engram-hub --tests PASS; public swarm_manipulation
6 PASS; engram-decision swarm 5 PASS; cargo fmt PASS. Strict Clippy initially found
the separately integrated ancillary reducer line bound and three local style
issues; fixes are applied and final strict rerun follows. Root just fmt/lint/test
and both independent review axes remain integration responsibilities. Inspection
signed registry is available but Inspect execution remains fail-closed pending its
next owner slice. No full-v6 canonical/native acceptance, provider run, operative
policy activation, or full-demo completion is claimed by this checkpoint.


## Inspection and full verification checkpoint (2026-09-17 UTC)

Inspection now requires exact original goal/design pins, the installed I1 physics
sensor profile, frozen part/mate/requirement membership and all corresponding
resources. The final stage requires independent public visibility, pose, stopped
motion, release and support readings across the frozen continuous dwell. Native
status alone is insufficient. Actual colon-delimited CAD requirements produced a
retained failing public admission test; exact original inspection requirement
syntax now passes. Battery-service observation modality admission is also wired.

Full-profile v6 now has an explicit fixed navigation/park wall budget of30 seconds
with unchanged5000 simulation ticks; lift remains<=10 seconds, manipulation<=180,
inspection<=60 and service<=600. This follows measured slow full-world native
execution; older profile semantics remain unchanged. A new exact candidate and
operative policy approval are still required by the campaign.

Draft44 binds every v6 verification, including UNKNOWN, to the frozen profile.
The v6 verifier admits up to512 observations while legacy versions retain128.
Canonical Outcomev1's256 evidence-reference cap is preserved: above255 readings,
an immutable CAS object contains the existing VerificationResult protobuf with
all original observation IDs and hashes. Outcome references that complete index
plus any checkpoint; every individual canonical Event/segment link is retained.
The index is a receipt over admitted public evidence, never independent evidence
of physical success. CAS reopen, tampering, symlink and513-entry refusals pass.

Observed final checks: public profile tests7 PASS; mission-filtered hub tests24
PASS (including existing related integration helpers); hub Clippy --tests with
-Dwarnings PASS; cargo fmt PASS; Draft44 generation/build/breaking PASS. Exact
RED/GREEN compressed logs and hashes are under
`tests/swarm/inspection_verifier/evidence/full-owner-v6/`. Full-root gates and
independent review remain with integration. Actual v6 cooperative/service/
inspection canonical native acceptance remains NOT_RUN; earlier actual v5
single-arm staged acceptance is retained separately and is not upgraded.

### Atomic verification index follow-up — 2026-09-18

Standards review identified that directly creating the final CAS name before a
complete write could leave a permanently truncated index after interruption.
The writer now creates a private exclusive temporary file, writes and syncs it,
then atomically publishes with `renameat_with(NOREPLACE)` and syncs the directory.
Existing digest names are never replaced; the ordinary hash, owner, link-count
and no-symlink gates still reopen the final bytes. Retained verification retries
also reopen the typed index and refuse a missing or altered object.

An injected partial write reproduced the old failure (the final address existed).
The corrected interruption, retry, no-replace, full 512-entry roundtrip, tamper
and link tests pass: 2 tests, 0 failures. Strict hub test-target Clippy passes.
Exact RED/GREEN/lint receipts are under
`tests/swarm/inspection_verifier/evidence/atomic-index/`. These file-system checks
do not qualify native operation or the full construction campaign.

### Bounded full-profile current stage context — 2026-09-18

The generated 24-stage parent exceeded the HTTP/model JSON limit when every
frozen request and every historical stage was repeated in current context. For
execution-profile.v6 only, current context now emits actionable READY stages
whose exact predecessors are canonically VERIFIED, and current RUNNING/UNKNOWN
stages. It includes the direct VERIFIED predecessor contexts needed by the fleet
readiness check, but gives skill requests only for current stages. Completed
parents retain their terminal stage context. Omitted historical stages are never
inferred VERIFIED; paginated execution results retain original history.

A peer sees the parent only when its exact joint stage is current (or the retained
terminal stage belongs to it); the primary predecessor witness stays visible
without giving the peer that earlier skill. Standalone service consent visibility,
all parent resources, immutable goal, 32-stage bound, authorization, and v1–v5
context behavior are unchanged.

The 24-stage projection reproduced RED (24 requests instead of one), then two
focused tests passed covering readiness, prior verification, UNKNOWN identity,
peer visibility and unchanged v5 projection. Strict hub test-target Clippy passed.
Receipts: `tests/swarm/inspection_verifier/evidence/context-window/`. An owned
native v6 fixture now additionally checks the public supervisor context before
pickup and after its intermediate verified outcome; that new run is pending.
The HTTP adapter separately must page whole parents by serialized JSON size.


### Full staged context evidence handles — 2026-09-18

A full-profile verification can retain 512 original observation IDs, exceeding
one HTTP context page if its full latest execution summary is repeated there.
Execution-profile.v6 staged parents now expose exact current and direct
predecessor execution IDs, stage statuses and revisions without that duplicate
summary. `get_execution` / the paginated owner `read_result` remain the source
for complete reports, outcomes and original observation references. No admitted
history, outcome evidence or authority changes. Standalone v6 tasks and older
profiles retain their summaries.

The regression starts with 512 retained observation IDs and an UNKNOWN current
stage after a VERIFIED predecessor. It checks both original execution handles,
status/revision, bounded context and unchanged v5/standalone behavior. RED was
observed; all three context tests and strict hub test-target Clippy pass. Receipts
are in `tests/swarm/inspection_verifier/evidence/context-summary/`. This focused
projection test is not a native 512-observation canonical acceptance run.
