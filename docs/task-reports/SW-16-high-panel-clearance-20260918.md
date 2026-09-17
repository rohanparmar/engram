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
