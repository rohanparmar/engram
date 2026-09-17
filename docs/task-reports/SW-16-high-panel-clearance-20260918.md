# SW-16 explicit high panel pickup

Status: IN_PROGRESS; pickup component qualified, loaded high transport pending.

The original 0.9 m south stock approach passes the paired pickup. Bringing the
bases to 0.75 m or 0.8 m makes the chassis overlap the wide panel edge during its
rise; the observed 0.8 m failure includes actual chassis/panel contact and stops
on the retained load guard. The separately named negative stock-access test now
preserves that diagnosed collision/overload behavior.

The additive mechanisms-v4 profile keeps all existing geometry, grasp impedance,
force, velocity, acceleration, payload and collision limits. It changes only the
explicit cooperative pickup clearance from 0.2 m to 1.2 m. Both real arms raise
the panel before HELD. Single-arm pickup and placement clearance remain 0.2 m;
v1/v2/v3 bytes and behavior remain selectable. The high panel can geometrically
clear the installed 1.1 m rail before final approach, subject to actual loaded
route qualification.

At the public native seam the old profile reaches HELD at tick7913 but the actual
panel bottom is only 0.197758 m (RED35.080s). The new profile reaches HELD at
tick21674 with the actual panel bottom between1.15 and1.25 m, both grasp bindings
active and real tool contact (GREEN95.487s, one test). Exact receipts and raw gzip
logs are in `tests/swarm/final_goal/evidence/resume-20260917/high-panel-*`.

This is 43.348 simulated seconds and95.487 wall seconds. A60-second monotonic
canonical lease cannot yet cover that measured native run; simulation tick bounds
must remain separate from a newly qualified v6 wall-clock allowance. No LIVE or
canonical successful construction claim is made by this component result.

The complete original-panel route now passes with the high-clearance profile,
real wheel actuators, both original grasps, original loose stock and actual final
floor release. It uses 0.10 m/s, retaining the original 0.15 rad/s yaw cap and all
force, collision and proximity checks. The route is a transport/floor-placement
qualification from authored robot approach poses, not default-start navigation,
CAD-latch installation, canonical verification or full-goal acceptance.

The first high route reproduced a turn failure: braking exactly on the 2 cm
arrival boundary repeatedly restarted motion. Loaded transport v2 now approaches
an internal 1.5 cm settling target and holds only while the unchanged 2 cm and
0.025 rad outer acceptance bounds remain true. An initial 1 cm internal target
proved unnecessarily difficult under finite traction and remained red; the
intermediate and final exact logs are retained. At 0.12 m/s the original northbound
corridor correctly stopped under the existing stopping-distance guard. Reducing
the declared route speed to the previously qualified 0.10 m/s passed that same
guard, without removing any collision geometry or widening clearance.

`tests.swarm.mechanisms.test_high_panel_transport.HighPanelTransportTests.test_high_panel_travels_original_complete_route_and_releases`
passed in 546.216 seconds. The exact recorder receipt and compressed raw log are
`tests/swarm/final_goal/evidence/resume-20260917/high-panel-route-slow.json` and
`.log.gz`; preceding red receipts are retained beside them. Root fmt/lint/test,
independent review, high-profile loss-of-grasp and combined-scene qualifications
remain pending. Single-part stock clearance remains a separate active diagnosis.
