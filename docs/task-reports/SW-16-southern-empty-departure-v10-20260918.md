# Empty departure around the parked replacement

Fresh v8 completed both rack bases from their original stock positions. Its next
empty northbound turn contacted parked C3 through A1.arm.roll and A1.arm.pitch,
stopping at tick 323540. A diagnostic south turn passed, but the immediately
following west turn also stopped on transient contact. That failure remains
retained; its contact pair was unavailable after the robot finished stopping.
After contact naturally cleared, new bounded commands reached the west corridor.
Neither failed execution was relabeled successful.

A wider departure was then tested in the separate retained v6 World, still at
its actual two-base placement with A1 facing east. No pose or velocity was reset.
Eight declared commands turned south, moved to Y=2, turned west, moved to
X=-4.725, then turned and travelled north to Y=5.4 before facing west. All passed
under the unchanged 5000-tick, 0.45 m/s empty-navigation limits. The sum of measured
command durations was 98.134 wall seconds; final completion was tick 416290,
observed 416300, with zero non-support contacts. C3 received no command.

The immutable full-v10 route candidate records those explicit pickup waypoints
for solar-01.base. Source candidate v3 preserves every original part, stock pose,
goal target and parent dependency. It changes no controller, service scope,
force, speed, pose tolerance or deadline. The exact v9 construction-only stow
scope remains. Old route/profile/scene versions remain registered and unchanged.
There are 743 bindings and 89 tasks, with the original 34 parents/96 requirements;
the changed parent has 26 stages, inside its existing 32-stage bound.

- Profile: `7efd4e7ed24536a7709468f37df0a8c385abe9c23675e7ac9e7b7a7ba3cad162`.
- Tuple: `b4ea8f4226803a970b80579dd9041e3b7efcc417e1f889490d2e089986ff7d1f`.
- Imported scene: `214035dc72a24d888f0f0f52d03ef577533b666fb5285b4d2d6ce3659b0af4dd`.
- Native model: `e16d7c3b4c7751cb99030a5b9a0b0862be11b27ed221ae953fba53c2822ef721`.

The route regression failed before the change. Fourteen scope, material, route,
native geometry, actual importer and tamper tests passed in 14.104 seconds.
Scoped Ruff and diff checks passed. Existing installed runtime fixtures and the
exact twelve immutable formatter paths now select v10. Exact original diagnostic
logs, probe sources, source inventories and check outputs are archived under
`tests/swarm/full_material/evidence/south-departure-v10/` with raw/archive hashes.

This is a route candidate grounded in retained-World component evidence. It is
not fresh v10 whole-route, canonical parent, independent final-goal or LIVE
acceptance. The separate v8 continuation is carrying the third base after its
explicit diagnostic recovery; its original third-parent failure remains open.
Root gates and independent review of this candidate are pending at source freeze.
