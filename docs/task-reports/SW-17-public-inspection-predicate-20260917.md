# SW-17 public inspection predicate

Bounded slice against source-v1 SW-17, SIMULATION_AND_SERVICE section 3 and
draft41 public inspection contract. The helper accepts only an explicit v6
terminal I1 inspection binding and observation.v7. It validates sorted named
parts, mates and requirements, frozen finite target poses, exact source profile,
finite prototype tolerances and a two-second minimum stable window requirement.
The owner must independently enforce that window over fresh signed samples.

A positive reading requires every declared part visible within the qualified
three-metre ray range, released, stopped, at its frozen pose and with required
floor support. Every exact declared mate must be observed, active, correctly
bound, aligned, stopped and free of latch fault. Invisible parts may omit pose
and always fail the positive predicate. Native ray distances refer to surface
hits, so they are not incorrectly compared with part-body center distances.
Quaternion sign equivalence is respected. No private evaluator is imported.

First positive test failed against the rejecting stub, then passed with the
predicate. Four final tests cover malformed/duplicate qualification, missing
parts, wrong identities/profile, unavailable/occluded/range failures, unsupported
bases, retained grasp, motion, pose/rotation errors, inactive/wrong/faulted mates
and nonfinite measurements. Managed standalone Cargo test passes; all-targets
Clippy with all and pedantic warnings denied passes. Formatting and diff checks
pass. Exact original failed and successful logs are compressed with hashes in
`tests/swarm/inspection_verifier/evidence/receipts.json`.

This helper is deliberately not wired into shared owner routing in this commit.
Coordinator owns module/schema registration, exact frozen goal/design/requirement
and floor-target membership checks, current source/manifest authorization,
signatures, correlation, freshness, stable window, Event/Outcome transaction and
parent completion. Shared routing must call validation before admission. Native
public sensing is separately implemented; no signed native/database inspection
Outcome, full constructed scene, independent evaluator agreement or LIVE result
is claimed here. Root fmt/lint/test and independent review remain pending with
the coordinator. No old profile or registration is changed.

Installed source identity is exactly `I1.construction.inspection`, matching the
frozen material generator and sensor resource. Four focused tests pass after
aligning this literal; the earlier hyphen draft was never an active profile.
