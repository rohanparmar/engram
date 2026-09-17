# Alternate rack-base approach around the parked replacement

The retained original-stock native World completed rack-02.base through a
bounded diagnostic west approach. C3 remained parked: World refused its attempted
native diagnostic navigation before effect. The loaded A1 physically retreated,
went west to X=-4.5, south to Y=3, turned east, and approached (-2.95,3,0).
A 0.12 m/s final leg stopped because its 0.144 m braking distance plus yaw margin
exceeded the measured rack/C3-wheel clearance. The explicitly declared 0.05 m/s
retry passed at tick 381840 in 93.228 wall seconds. No guard was reduced.

The original floor place command then reported PLACED at tick 398871, observed
398900, after 90.321 wall seconds including release and stow. Public readings:
part position (-1.9999893,2.9999611,-0.0000134), floor support 59.33088 N,
part speed 9.42e-10 m/s, angular speed 1.69e-12 rad/s, grasp inactive and binding
valid. Both rack bases now occupy their original CAD target poses in that
physical World. No native pose, velocity, geometry, force limit or C3 location
was assigned. This is diagnostic component evidence, not installed-route,
canonical Outcome or final-goal acceptance. The raw log also retains a rejected
named-floor observation call, followed by the valid public floor reading.

The new immutable full-v8 candidate records the successful west-side approach
for rack-02.base only. Its final CAD part target, all original stock poses,
34 construction parents and 96 requirements are unchanged. The source candidate
is versioned v2; v1 remains. It declares finite loaded waypoints, preserving the
original 30000-tick duration and existing caps, with only the short final leg
lowered to 0.05 m/s. C3 receives no task or ordinary authority. Other rack-02
approaches still need physical qualification; this change does not imply they
clear C3. There are 739 bindings, 89 tasks, at most 29 bindings per parent.

- Profile: `95c5e020ac6ed0d23a0d4f4ca4cd79bdba31b27c139071a55968efa7efff84d9`.
- Tuple: `ac4b8cc0af0e32e50eff67c431d21b8e8a6f2a027f04ff5b828327d04894b8dd`.
- Imported scene: `42e767c3e04b14954fe20f28e9654b9e0b0eb02d7da70daab5842650c0f83483`.
- Native model: `28f7455dc677c539ca27e7c3ea432a484cb8499639885c36ec218ca5c4157362`.

The public route-material regression failed before the change. The earlier test
requiring every forward leg to equal 0.12 m/s was adjusted only for the explicit
new 0.05 m/s final approach. Ten material/route/native-geometry/actual-import and
tamper checks passed in 6.366 s; scoped Ruff and git diff checks passed. Command:
`PYTHONPATH=.:python:gen/python PYTHONDONTWRITEBYTECODE=1`
`/Users/rohanparmar/Desktop/engram-swarm-physics/.venv/bin/python -m unittest`
`tests.swarm.full_material.test_material tests.swarm.full_material.test_routes`
`tests.swarm.full_material.test_scene`.

Exact diagnostic logs, actual native frames, original ff5d6328 runtime source
inventory, probe sources and test outputs are in
`tests/swarm/full_material/evidence/west-approach-v8/receipts.json`. Fresh v8
original-start qualification, independent review, root gates and canonical/final
evaluator agreement remain pending. No LIVE or model call occurred here.

A parallel integrated v7 canonical battery test stopped with SERVICE_STAND_LOST
at tick 41270 after measured replacement latch and postcheck return. This route
slice changes no service or manipulation controller. Whether the new global
stow trajectory or native cache contributes is under separate differential
investigation; full-v8 battery compatibility is not claimed by these route tests.
