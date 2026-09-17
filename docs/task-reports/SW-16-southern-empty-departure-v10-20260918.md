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

Fresh original-start qualification on frozen cc6917be subsequently passed all
75 installed stages for rack-01.base, rack-02.base and solar-01.base, with no
route recovery, pose reset, injected waypoint or skipped stage. PLACED ticks
were 140080, 322082 and 443092; final observation tick was 443100. The measured
sum of stage wall durations was 1662.835 seconds. This includes successful
execution of all eight new southern departure stages at the former v8 failure
location. C3 received no command.

At the final cut, the two rack bases retained 59.33088 N floor support and the
solar base retained 64.478058871 N. All three grasp connectors were inactive,
linear speeds were below 9.43e-10 m/s, and angular speeds below 4.80e-12 rad/s.
The solar base was at (-7.999984219,6.999979291,-0.000000600) metres. A1's public
reading had zero non-support contacts. physical_effect_verified remains false
for these native readings: no canonical Outcome or full-goal acceptance is
claimed. The remaining 31 original parents still require qualification.

All 105 source/asset hashes were rechecked unchanged at this cut. Exact logs,
four actual native frames, final public readings, source inventory and export
script are retained with five archive/raw hash pairs in
`tests/swarm/full_material/evidence/fresh-v10-three-bases/receipts.json`. An
initial read-only JSON export rejected a dataclass; the corrected asdict export
changed no World state. Both the export error and successful retry remain in
the exact log. The qualification returned to the retained Python session, so
there is no invented successful process exit. Subsequent continuation and
service overlap will be recorded separately from this pure-route checkpoint.

## Retained original-world continuation and service

After the exact three-parent checkpoint, the installed C1/S1 battery exchange
was admitted at tick 443100 alongside A1's next original parent, solar-02.base.
Its second empty navigation stopped at tick 447130 with OBSTACLE_DETECTED;
observation at 447200 retained that FAILED execution. Actual ray inspection
identified A1's own articulated arm.pitch geometry at 0.72544 m. No external
contact occurred. This is a public proximity self-filter defect, not a fourth
placed base. The exact negative and native ray probe are retained under
`tests/swarm/full_material/evidence/v10-fourth-parent-stop/`.

The already admitted service continued alone in the same World and completed
at tick 480865, 37765 physics ticks after admission, inside its original
100000-tick bound. No reset, replacement command, pose mutation or energy
mutation occurred. A1 remained FAILED. The replacement pack had 71.088 N actual
bay contact and 2.15e-7 m connector error; the old pack retained exactly
5.627826222134701 Wh from isolation, and replacement energy plus measured draw
remained 450 Wh within numerical tolerance. The service reading records real
postcheck motion, cradle support, released grasps and 0.7986 m departure.

The first service-only observer stopped at tick 458000 when it requested pack
telemetry during bus isolation. A corrected read-only observer records that
explicit unavailability and resumed the existing service. Both scripts and the
original traceback remain in the raw archive. The final 22865 physics ticks
were observed in 75.665 seconds; the earlier observer segment is not included
in that wall-time measurement. Total post-route-stop advance was 33665 ticks.

The seven service archive/raw hashes, six fourth-stop archive/raw hashes and
105 unchanged production source hashes were verified. This is native component
continuity, with real overlap from ticks 443100 through 447130, not canonical
Outcome, provider, LIVE or full-goal acceptance. Unit/root gates were not rerun
for this evidence-only append. Public receipts and original log/frames/scripts
are under `tests/swarm/full_material/evidence/v10-service-continuation/`.
