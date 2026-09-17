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
