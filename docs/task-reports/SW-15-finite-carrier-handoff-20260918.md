# Finite native carrier handoff

This bounded SW-15/SW-18 implementation supplies the missing physical seam for
useful C2 cargo work. It is not canonical task handoff, six-worker acceptance,
an installed profile, or a LIVE activation. The coordinator assigned this
component while the campaign task graph remains PROPOSED.

## Physical interface and unchanged contracts

The trusted native World accepts an explicit `CarrierSupportTarget` for one
original part and one unparked carrier. A1 uses its existing bounded arm to
place onto the two original finite forks, releases only after actual support,
pose, relative motion and the original 1,000-tick release dwell, and later
retrieves the same part. C2 uses existing loaded wheel control and collision,
footprint, mounted-pack, energy, deadline and cancellation checks. No cargo
weld, fake grasp, pose setter, contact override or result injection carries it.

The new native occupancy is conservative physical exclusion, not canonical
cargo ownership or task authority. Unknown cargo remains occupied; ordinary
drive, lift, docking and service cannot take over the carrier. The helper is
included in checkpoint implementation identity and retains its exact target
configuration. No compatibility with older native checkpoint implementations
is claimed. Empty target configuration preserves existing behavior.

The source-derived stop checks use the original World profile's separate
`stopped_speed_m_s` (0.025 m/s) and `stopped_yaw_rate_rad_s` (0.06 rad/s).
Relative transfer speed remains 0.02 m/s, release stability remains 2 simulated
seconds, payload remains 30 kg, and all original geometry and actuator limits
remain unchanged. Target drift and the existing measured mechanism envelope
also guard an in-flight handoff.

The originating requirements are [SW-15 and SW-18](../campaigns/swarm-demo/source-v1/TASKS.jsonl)
and [simulation sections 1–3 and 6](../campaigns/swarm-demo/source-v1/SIMULATION_AND_SERVICE.md).
This slice changes no EMP, API, protobuf, database, policy, generated client,
canonical custody or verification contract. Source and assets are the existing
repository-authored synthetic models; no dependency or third-party artifact is
added. All 28 original CAD parts retain their original geometry, mass, stock
positions and final goals.

## Retained diagnosis

The first public World test was RED because no carrier-support implementation
existed. Subsequent native attempts retained their actual failures. The rack
base pickup and its first two qualified route legs succeeded. A diagnostic
then exposed an invented mixed-unit whole-body velocity norm; the corrected
guard uses the existing separate profile fields above. Waiting 5,000 native
ticks did not remove the original stop and is not claimed as a correction.

The next measured failure was finite arm reach: the x joint reached its
unchanged 0.65 m limit with the tool still 107.18 mm short. A new empty-carrier
approach brought the handoff within reach, without changing the rack prefix.
The forks then carried 78.39 N, but the open rack frame remained tilted while
the arm correctly retained it. Exact contacts showed both forks supporting
only the same rail, approximately 249 mm from the frame centre of mass.
Centering that frame instead caused an actual carrier-mast collision. Neither
failure was suppressed by changing the frame, forks, contact rules or limits.

The current fixture therefore qualifies the original solid `solar-04.base`.
Its original stock pose is (-9.7, 7.75, 0.01). The commissioning A1 pickup and
first two loaded legs are taken from the declared full-v10 route: pickup from
(-9.7, 8.7, -pi/2), reverse to (-9.7, 9.8, -pi/2), then turn east. Their actual
qualification is part of this test; they are not represented as the previously
qualified rack prefix. The new handoff puts its centre 0.85 m ahead of C2's
base, clears the unchanged mast, and uses the original finite fork surfaces.

The first solid-base run reached actual release with both forks supporting the
part and no arm attachment, but failed the unchanged 15,000-tick command bound.
A complete per-tick diagnostic measured 417 resets of the inherited absolute
part-speed predicate. Both-fork support and frozen pose predicates stayed true;
the measured maximum part-to-fork relative speed was 0.011152 m/s, while the
legacy combined absolute linear/angular value reached 0.082849. The empty tool
reached its required clearance after 493 ticks. One preceding diagnostic logger
failed to serialize a NumPy boolean; its partial output is retained separately.

Only the new carrier release path now uses its existing measured relative
support predicate and the separate recipient stopped checks. Frozen pose,
orientation, both fork loads, payload, mechanism envelope, tool clearance and
the entire 1,000-tick dwell remain required. Existing static support release
uses its original predicate. The next native run physically placed the part at
tick 39,654, carried it more than 0.15 m, followed with the empty A1 base, and
retrieved the same part to HELD at tick 49,235. Its final assertion then failed:
replaying the historical placement receipt re-claimed the now-empty carrier.
The original pre-retry empty-occupancy assertion passed. The 224.051-second
negative is retained; the fix restricts occupancy mutation to a newly accepted
command while exact historical commands retain their original result.

A separate actual recipient-motion negative applied an external force to C2
during approach. It reached UNKNOWN with CARRIER_HANDOFF_MOVED at tick 33,801,
retained the original held part and carrier exclusion, and returned unchanged
results for exact retry and cancellation. This is a native fault injection;
the positive path uses no force, pose, velocity or contact injection.

## Actual component qualification

Implementation `d39ec714` is unchanged through the final qualification. The
fixed native sequence placed at tick 39,654 with 32.132 N and 32.221 N measured
on the two forks. C2 carried the original part 0.23877 m, completing at tick
44,730. The empty A1 followed, retrieved the same part to HELD at tick 49,235,
and the historical placement retry left the now-empty carrier unoccupied.

| Actual check | Cases | Test seconds | Result |
| --- | ---: | ---: | --- |
| Original load/carry/retrieve and historical retry | 1 | 241.533 | PASS |
| Moving recipient during handoff | 1 | 129.918 | PASS |
| Upward-force support loss | 1 | 174.980 | PASS |
| Measured overload | 1 | 164.382 | PASS |
| Binding refusal | 2 | 4.654 | PASS |
| Existing nonfinite, overspeed and joint-range guards | 3 | 1.816 | PASS |
| Supported sliding after settled fault preload | 1 | 173.515 | PASS |

All physical faults preserve UNKNOWN, conservative occupancy and original
retry/cancel results. Loaded faults zero wheel controls and refuse ordinary
drive. Overload measured 417.148 N. The first two sliding fixtures applied an
abrupt lateral force and safely encountered support loss before the intended
slip predicate; their failures remain retained. The corrected test settles a
100 N downward fault load for 100 ticks, then ramps the lateral force to 180 N
over 50 ticks. It reaches CARRIER_CARGO_SLIP with 182.523 N support and measured
relative speed 0.041372 m/s. Only the fault fixture changed; no production,
profile, geometry, friction, force limit or acceptance threshold changed.

The seven component tests are included in `tests/swarm/native/run.py`.
Reproduce them with `python -B -m unittest tests.swarm.carrier.test_handoff -v`
and the checkout's root, `python` and `gen/python` on PYTHONPATH. The receipt at
`tests/swarm/carrier/evidence/receipt.json` contains exact qualified commands,
source hashes, all 67 lossless original archive/raw pairs and all failed
attempts. Public payloads passed the unchanged secret-scanner rules before
compression. The final test-only formatter change has identical Python AST;
both byte hashes and the pre-format test source are retained. Scoped Ruff
formatting/lint and diff checks pass.

## Independent review and remaining acceptance

Standards review of `d950dc42...d39ec714` found no hard violation or actionable
baseline smell. It checked finite contact/load, separate stopped and relative
motion units, unchanged dwell, conservative occupancy, historical retries,
control exclusion, source identity and DCO. Spec review of the same range found
no blocking source finding against SW-15/SW-18 and simulation section 3. Neither
review inferred canonical custody or full mission acceptance. Final test and
evidence delta review is requested separately.

Root `just fmt`, `just lint` and `just test` are coordinator-owned integration
checks and remain required; they were not repeated in this older isolated
component worktree. No task-graph DONE status or full-demo acceptance is inferred.

This commissioning fixture does not install the mission energy/battery layout;
qualification with those unchanged physical loads belongs to installed-route
integration. Existing loaded transport energy and mounted-pack guards remain
in the shared controller.

Canonical evidence, reservations, durable task/cargo handoff, installed route
integration and two useful concurrent jobs with all six workers remain separate
work after the native component is physically qualified. No provider call,
LIVE budget charge or operative policy activation occurs in these tests.

## Reviewed integration and completed original root gate

The carrier component was integrated on `38ef76c7` with the existing proximity
and generation checkpoint identity entries preserved alongside `carrier.py`.
The unchanged component source passed independent Standards and Spec review,
including the final supported-slip evidence delta. Eighteen combined native and
control cases passed in 235.384 test seconds (240.030 wrapper seconds): the real
carrier load/carry/retrieval case, two binding cases and 15 legacy World cases.
This is native component evidence; installed battery/energy geometry, canonical
handoff and useful six-worker overlap remain unqualified.

The later test-only Homewalk canonical-ordering correction and owning-manifest
source-pin refresh produced `b872da0409edf061aad435b0900fb6dec096aa75`.
On that source, root fmt passed in 6.227 seconds and lint in 82.833 seconds.
The first full-root attempt then failed after 224.199 seconds because its offline
package check could not locate the locked `blake3` wheel. All five existing
wheelhouse artifacts were checked against their manifest and lock; with the
explicit wheelhouse and integration flag, the package check passed in 5.363
seconds. No dependency or test constraint changed.

The unchanged `b872da04` full-root retry subsequently finished with exit 101
after 3,617.997 seconds. Its `homewalk_native_consent` suite had ten passed and
two failed cases: independently hashed collection endpoints and unsupported
version records differed under the workspace JSON feature configuration.
The full original output remains a failed gate. The separate test-only fixture
canonicalization and broader core regression are being qualified independently;
they do not retroactively turn this run into a pass.

The packet `tests/swarm/carrier/evidence/integration-gates/receipt.json` retains
all original command/source/time metadata and raw logs, including pnpm automatic
configuration changes, missing clang-format, the intentionally canceled first
root run, stale Homewalk manifest and offline-wheel failures, and the final
native-consent failure. Every compressed/raw pair is hashed and length checked,
and original text was secret-scanned before compression. Runner source is also
retained to make the qualified environment reproducible. Existing component
receipts remain unchanged. Final corrected integration gates, installed energy,
canonical reservations/custody and full fleet acceptance are still required.
