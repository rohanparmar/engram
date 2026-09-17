# SW-17 signed inspection collector

`open_inspection` provisions exactly `I1.construction.inspection` using a separate
`inspection-delivery.v7` journal identity, observation.v7 payload and
`swarm-robot-observation-v7` envelope registration. It joins atomic `poll_batch`
at ordinal 3, disjoint from S1 service; duplicate ordinals within one robot batch
are refused. Both sources may be absent before their first named command, with
no invented baseline Event. Active unavailable samples retain available=false
and no Reading. Legacy constructors, payload identities and journals are unchanged.

New tests extend actual signed-original journal roundtrip/reopen checks to v7
and duplicate/colliding batch ordinals. They are not yet claimed passing: both
initial managed test attempts stopped compiling the inherited shared Hub owner
on new Inspect/ConstructionInspection match arms and task-context fields, before
collector tests ran. Canonical owner owns that compatibility checkpoint. Exact
logs are preserved under `tests/swarm/odometry/evidence/inspection-collector`.

Prerequisites: helper 3d5f18d8 + 901f7fbc and schema export 418194b8, plus the
coordinator's current compiling owner. This checkpoint is reviewable source,
not successful runtime or delivery evidence. Narrow tests/Clippy, native/database
I1 integration, root gates and independent review remain pending. No policy or
physical authority changes are made.

## Integrated signing checks and floor observation closure

With canonical checkpoint 3d5c6dff and its prerequisites, five collector tests
pass including v7 signing and batch collision checks. A temporary local explicit
legacy Inspect rejection in coordinator-owned bootstrap_fleet was needed to
compile this earlier base; it is excluded from these commits.

Review of native gateway c89e4ebf found that floor placement emits observation.v5,
which the construction collector rejected. A signed-journal regression reproduced
that exact rejection before the fix. Explicit v5 payload/envelope selection and
its service-profile registry now preserve the original floor evidence under the
construction manipulation domain and ordinal 2. Legacy manipulation remains v3.
All six focused tests pass (0.27 s), including v4/v5/v6/v7 originals, exact reopen,
wrong sequence refusal and incompatible domain checks.

Strict library Clippy remains blocked by shared owner function-length findings
in check_manifest and policy request. A diagnostic rerun allowing only that lint
then identifies existing bootstrap_fleet similar_names, map_unwrap_or and
nonminimal_bool findings. No strict-lint pass is claimed; responsible owners
were notified. Both original failures and final test logs are preserved. Native
I1/service/floor evidence through owner database admission and full root gates
remain unrun in this lane.
