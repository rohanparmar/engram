# Scope construction stow to its exact CAD parts

The integrated full-v7 battery failure reproduced from its original admission
tick 5780: the global construction stow trajectory ended UNKNOWN at tick 41270
with SERVICE_STAND_LOST. The native contact list loses every C1 chassis/stand
contact at 41269; support returns one tick later. A controlled no-stow comparison
at the same admission completed at 43315. Both retain the original physics and
guards. The exact 304.922-second causal probe, source pins and public readings
are retained under `tests/swarm/full_material/evidence/release-scope-v9/`.

The immutable full-v9 tuple now lists the exact 28 original CAD part identities
whose supported release includes empty-arm stow. Composition requires equality
with the frozen CAD inventory; controller construction refuses unknown,
duplicate or unsorted identities. This is not a robot-name or part-prefix rule.
Battery packs retain their separate original release motion. Their stand-loss,
support, latch, finite motion and deadline guards are untouched. No service
phase, force, speed, stable interval or command authority is changed.

The private checkpoint records the exact identity list and explicit
`supported-release-stow-scoped.v3` profile. Full-v6/v7/v8 remain registered with
their existing global stow behavior and immutable bytes. Earlier profiles retain
their previous release behavior. The new routes, original starts, CAD target
poses, 739 bindings, 89 tasks, 34 parents and 96 requirements are unchanged.

- Profile: `60d19ac0aaf30c65e77c5437336756a5efa9c6cfb819c78a8466bc2444ae2ca9`.
- Tuple: `481b8827474e69e247920f445a9ba2c157801799b7eaea534e0b10fb189193b3`.
- Imported scene: `cb5c751006519a8b03aaded9dcfc63595eea79c0127ceebe90ac856e0a84242a`.
- Native model: `a76bbc41cf929ec09c691be2d9e5e71b541f99a6043a772d3d0fda8498085b9b`.

Scope admission, old-profile compatibility, material, route, actual native
geometry/import and tamper checks passed 13 tests in 14.472 seconds. The initial
RED includes the absent World parameter plus an incorrect test-only StockPart
attribute; the latter was corrected to the existing nested CAD identity. Asset
export initially lacked the local Three.js dependency link, then refused the
partial output directory on retry; the partial directory was preserved outside
the repo before successful export. Exact failures and successful bytes remain
archived, without private identity or checkpoint contents.

Scoped native construction stow and support-loss tests and the installed v9
service regression at tick 5780 are being executed against this frozen source.
Their results, independent review and integrated root checks are pending at this
source checkpoint. Earlier v8 first-base placement is preceding evidence, not
v9 full-route acceptance. No canonical service success, full goal, LIVE call or
operative activation is claimed here.

The two native scoped-construction tests subsequently passed in 105.204 seconds.
Actual supported placement reached PLACED at tick 11202, observed 11300, with the
empty tool inside the declared stow footprint. The negative lifts the released
part only as an explicit fault injection and retains UNKNOWN/RELEASED_SUPPORT_LOST.
Both use the disclosed precompile commissioning fixture beside original stock;
they are controller component evidence, not an original-start route. Command:
`python -m unittest tests.swarm.mechanisms.test_mechanisms.CadPickupTests.test_exact_part_scope_keeps_construction_stow tests.swarm.mechanisms.test_mechanisms.CadPickupTests.test_exact_part_scope_keeps_stow_support_loss_unknown -v`
with the pinned native interpreter and `PYTHONPATH=.:python:gen/python`.
The exact output is archived in the same receipt directory. Production Python
and installed tuple bytes remain frozen at source commit `553c9468` while the
independent actual battery test runs.

Independent native requalification at fixed `553c9468` passed in 168.343 wall
seconds. It constructed the installed v9 tuple without overrides, admitted the
battery exchange at tick 5780, and observed COMPLETED at 43315 (native release
43287). Measured postcheck start/peak/return were 34082/34634/35216; clearance,
stand lowering and departure remained separate physical phases. Final replacement
bay latch was active/aligned with 71.087905 N actual contact and 2.21e-7 m error.
The probe confirmed every source hash remained unchanged. Its exact script,
output, receipt, final public readings and manifest are archived here; private
native checkpoint arrays remain local. No canonical Outcome or LIVE result is
inferred from this positive component run. Independent Standards and Spec
reviews found no blocker in the fixed source slice.
