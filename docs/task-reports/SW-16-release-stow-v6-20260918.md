# Bounded empty arm retraction after supported release

Actual full-v5 original-stock execution completed the first rack base, then its
next northbound empty approach stopped at tick 156840 with `CONTACT_DETECTED`.
Actual contacts were `north-wall` against `A1.arm.z`: placement had left the empty
arm extended, while the earlier successful approach started with a compact arm.
The base/ray clearance did not imply clearance of the extended mechanism.

The new immutable full-v6 tuple enables
`engram.swarm-demo/supported-release-stow.v2`. After the existing physical
support/release conditions and measured normal tool clearance, the empty tool
retracts to base-local X=0.75 m and Y=0, preserving height and orientation. It
uses the same finite actuators, acceleration/velocity/force limits, contact
guards, original execution identity and deadline. `PLACED` follows stopped
retraction and continuous actual part support/pose/motion checks. Support loss
during retraction is `UNKNOWN` before contact handling can downgrade the reason.
No body, joint pose, velocity, geometry, or acceptance tolerance is reset.

Legacy profiles default to the original release behavior. Full-v1 through v5
artifacts remain unchanged. New profile:
`d7453c9596acd3e3bd496b846e8f833cb2222155c9abec228b17c1428878d5a8`.
New imported scene:
`86e58e28a3f67d64d905aa74127729eeb62e80ea561b50513be1d6cc558fbc1a`.
New native model:
`672ca8a863dc73b3f23ed871db4eadffcc300ca2ae68ed3dcc005fce3f31e5c4`.
The 735 bindings, 89 tasks, original 34 CAD parents and 96 requirements, stock
poses, geometry, and route motion bounds are preserved.

The public native controller regression failed on the extended released tool
in 39.873 s. Initial stow positive passed in 52.997 s. A support-loss injection
revealed contact handling could produce STOP_REQUESTED first; the corrected
guard passed both actual stow and support-loss tests in 95.354 s. The unchanged
legacy pickup/release test passed separately in 42.490 s. All eight full material,
route, native geometry and actual importer/bootstrap checks passed in 7.241 s.
Scoped Ruff format and lint passed. Exact unmodified RED/GREEN logs and digests
are retained in `tests/swarm/full_material/evidence/release-stow/receipts.json`.

Native commands use `PYTHONPATH=.:python:gen/python PYTHONDONTWRITEBYTECODE=1`
and `/Users/rohanparmar/Desktop/engram-swarm-physics/.venv/bin/python -m unittest`
with `tests.swarm.mechanisms.test_mechanisms.CadPickupTests` test names
`test_supported_release_stows_empty_arm_before_reporting_placed`,
`test_support_loss_during_empty_stow_stays_unknown`, and
`test_native_cad_pickup_and_supported_release_preserve_the_28_part_inventory`.
Material checks use `tests.swarm.full_material.test_material`, `test_routes`,
and `test_scene`.

A fresh full-v6 original-start World is running the complete route in parallel.
This component evidence does not yet establish subsequent north-wall clearance,
all-parent feasibility, canonical Outcome, or final-goal acceptance. Full gates
and policy activation remain coordinator-owned; no LIVE execution occurred here.

Two additional public-controller interruption checks passed in 98.625 s without
runtime changes after `ff5d6328`. A placement whose original 4000-tick deadline
expires during RELEASE_STOW returns FAILED/DURATION_EXCEEDED under its original
execution; cancellation during that phase returns STOPPED/CANCELLED. Both retain
the actually supported released part and do not report PLACED. Exact output is
`interruption-green.log.gz` in the same receipts file. Test names are
`test_empty_stow_retains_the_original_place_deadline` and
`test_cancel_during_empty_stow_stops_under_original_execution`.

The fresh full-v6 original-start route now closes the exact wall regression.
All first-parent native stages completed, including actual floor placement and
empty-arm stow at tick 140080 (recorded at 140100). In that same World,
`rack-02.base-s07-A1-navigate` completed at tick 159590 with zero non-support
contacts, reaching Y=9.745955 m beside the north wall. The v5 version stopped on
that leg at tick 156840 with actual wall/arm contact. No pose or controller
mutation intervened. Captured source hashes match `git archive ff5d6328`.
Exact log prefix and captured source inventory are retained as
`native-v6-wall-clearance-green.log.gz` and `native-v6-source.json.gz`. The full
route continues; later parents and final canonical/evaluator agreement remain
unqualified.

Paired A1/L1 release-and-stow now passes the actual native cooperative component
fixture: 1 test in 281.341 s, PLACED at tick 29385 after acceptance at tick 6800.
Both released tools are compact and stopped, the actual assembly latch remains
active, and neither worker retains the panel. The fixture uses its existing
commissioned support chain and mechanism profile; this is not original-stock
full-scene or canonical acceptance. The new test uses the full material's already
frozen 30000-tick placement command. An initial attempt with the older fixture's
20000-tick command correctly timed out at tick 26800 during release/stow and
returned UNKNOWN/ASSEMBLY_EFFECT_REQUIRES_RECONCILIATION (1 failed assertion,
234.306 s). That original failure and exact source are retained alongside the
30000-tick pass; no runtime or legacy fixture deadline was increased. The test
is `tests.swarm.assembly.test_cooperative_assembly.CooperativeAssemblyTests.
test_pair_stows_both_released_tools_before_reporting_placed`, using the same
native Python command and environment above. Exact outputs and both source
variants are the four `cooperative-*` gzip members in the receipts file.
