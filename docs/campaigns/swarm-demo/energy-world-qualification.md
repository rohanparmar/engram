World energy integration qualification — 2026-09-17

Frozen DCO owner commit 3514115e37e898877643101526a905310cda4e11, direct parent
1393f4649ab3d6bbb5cc07ebc748b26d3472dd4e (equivalent cherry of module f01c612f).
Branch task/SW-19-energy-world is pushed and clean. Only world.py and the focused
World test changed. Parent owns integration, independent reviews and ledger.

Public local Python seam: World(..., energy_profile=validated_profile),
energy_observation(robot_name), private energy_snapshot(). No transport, canonical
agent context or authority was added. The supplied synthetic profile has explicit
10x energy acceleration; this is modeled data, not hardware calibration.

Each completed native tick samples matched transmitted actuator force/velocity
before the existing final mj_forward. Independent full-pipeline native tests
measure that work for original and cached construction stepping, prove exact
qpos/qvel parity and distinguish the wrong post-forward sample. Energy depletion
retains the completed tick, supplied work and unserved deficit, zeros controls,
marks active executions UNKNOWN and refuses another native tick. It does not undo
physical work or prove a stopped pose. Initially empty supply cannot power a tick.
Native accounting input failure also pauses without inventing a valid account.
Profile robot names and native actuator root-body ownership must match the World.

Healthy private checkpoints commit complete energy profile, all ten pack states,
flow totals and energy.py source SHA. Faulted successful checkpoints remain refused;
energy_snapshot remains available to the private evaluator. No enabled-state
restore has been implemented or claimed. WorldFrame/RobotSample stay unchanged.

Charging is NOT integrated: this hook supplies no ChargeConnections. data.contact
before the final forward is force-evaluation/start-state evidence. Future charging
must retain matched work and require conservative start and fresh end contact after
the existing forward, with no extra pass. Module-only contact fixtures do not prove
within-tick disconnect handling. No SW20 docking, SW21 physical swap, low-energy
eligibility, reserve dispatch gate, active gateway registration or full SW19 claim.

Observed red/green: 01 missing constructor/02 idle; 03 ignored depletion/04 hold;
06 foreign actuator/name and unlatching accounting fault/07 refusal; 08 absent
checkpoint commitment/09 full metadata. Attempt05 is retained honestly: it included
an incorrect subTest/assertRaises access and ineffective sensor-callback injection.
Corrected06 uses explicit synthetic native control-callback corruption; it is not
a naturally occurring depletion event. All receipts preserve source preimages.

Final checks: 35 physics tests PASS (receipt11, 45.610 s whole command); 15 module
tests PASS (12, 0.261 s); scoped Ruff lint/format and diff check PASS (13/14/16).
Final native integration suite contains eight added tests. Original pre-change main
90f924422622e58e437e663b4ca2e609d73e11dd baseline was captured before this change.
Receipt15 compares the same original/construction runs: all five hashes per world
(frame, integration state, metadata, MJB, model) match exactly. Host-specific hashes
are qualification evidence, not new cross-platform golden assertions.

No downloads, model calls, physical dispatch, operative policy activation or root
fmt/lint/test were run; the coordinator owns integrated gates under the user's
bounded-check instruction. This is partial campaign evidence, never task DONE.

Coordinator integration at `29cec505`: energy module and World checks passed
together in 11.861 seconds. Source snapshots and exact outputs are retained in
[evidence](evidence/construction-energy-integration-20260917.json). This does not
activate the energy profile in the gateway or establish charging/swap acceptance.
