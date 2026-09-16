# Physics, construction, energy and maintenance

## 1. Robot profile
Use original or properly licensed robot models with simple, reliable actuated wheeled bases. Do not spend the critical path training humanoid gait. Robot meshes must remain professional, mechanically legible and consistent with simulated joints. Every robot body and movable asset is dynamic or properly constrained in MuJoCo; a decorative skeleton cannot masquerade as a simulated manipulator.

| Worker | Minimum capability |
|---|---|
| C1, C2; parked C3 | 30 kg carrier/fork-lift platform, actuated drive and lift, pack bay, docking, load sensing; not a general grasp arm |
| A1 | Mobile manipulator, 10 kg manipulation payload, assembly tool and supported module-replacement interface |
| L1 | Mobile manipulator, 10 kg manipulation payload; can assist lifts and assembly |
| I1 | Mobile inspector, fixed/actuated camera and contact/proximity checking where declared |
| S1 | Mobile service manipulator, >= 5 kg payload, pack/module handling, reserve sufficient for recovery |

A solar panel is 16 kg in the demonstrator, requiring A1+L1 for its manipulation. Carriers can transport it on a pallet but cannot install it alone. Smaller assembly parts fit one arm. Battery packs are 4 kg; service replacement module <= 1 kg. These are **synthetic model parameters**, not product specs or hardware certification. Fix inertias, COM, friction, joints, limits and tool frames; reject inconsistent mass/inertia or unreachable workspaces.

## 2. Baseline controls
Wheel torque/velocity controllers actuate actual drive joints; acceleration, maximum speed and stopping bounds come from profiles. Local route following uses approved nav/waypoints plus real proximity observations and resource reservations. Never drive by assigning base qpos per frame.

Arm motion uses a bounded IK/trajectory controller with joint/velocity/force limits, collision checks and approach/retreat phases. Tool alignment, grasp/latch and support need observed pose/contact and sensor status. Damping/PD or an existing qualified controller is sufficient; new learned control is not a release prerequisite. PufferLib-based learned controller experiments may be added after the deterministic controller passes, with the exact policy artifact disclosed and separate evaluation.

Cooperative lift is one multi-worker task: reserve both arms, carry target and load share; arm-ready barrier; bounded common trajectory; synchronized cancel-to-support; both load limits enforced. Do not simulate a heavy panel as parented to the leader with the other arm merely animated. Allowed mechanical abstraction is a modeled lifting connector with verified alignment and enabled predeclared constraints. No agent can arbitrarily enable welds.

## 3. Mechanical assembly abstraction
Create connector frames and predeclared latch constraints for the accepted CAD mates. The skill checks part IDs/type, tool capability, relative position <= 0.02 m, orientation <= 3 degrees, low relative speed <= 0.02 m/s, required contact and support, then performs a declared dwell/operation before enabling the latch. Defaults are prototype acceptance parameters and versioned. A panel must remain supported and stable for 2 simulated seconds after release. These abstractions substitute for thread-level bolt simulation and must be disclosed.

Constraint activation must not pull a distant part into place. Its target is the approved mate, with residuals within tolerance before enabling. Negative tests offset/rotate the part, remove a required component, sever a latch, overload a lift and occlude inspection. Success only follows observed checks and an independent final evaluator. No 'completed component' model swap or hidden prefabricated assembly appears.

Construction modifies route occupancy. Dynamic obstacles or installed assemblies invalidate affected route reservations/nav revisions. Static Navcat paths are advice, not permission to traverse newly blocked geometry. If incremental nav baking is too broad, use explicit work-zone exclusion overlays and local collision/yielding with replan; tests must cover closed passage and changed loading footprint.

## 4. Battery model and planning
Physical source state is maintained by the simulator, not by the planner. Use a disclosed model:
`P_draw = P_idle + sum(max(tau_i * qdot_i,0)/eta_i) + P_tool + P_aux`.
For linear actuators use force*velocity; do not double count wheel/base work. Initially no regenerative credit.
`E_next_Wh = clamp(E_Wh + (eta_charge*P_charge-P_draw)*dt_sim/3600, 0, C_usable_Wh)`.

Account for powered-idle waiting and service worker energy. Current/voltage/SoC estimate is public telemetry with configurable error; ground energy determines depletion. Usable capacity is a property of the installed pack and its health. Clamp and fail on nonfinite states; preserve energy conservation logs. Accelerated discharge/charging, if selected, has a single visible profile multiplier and is not real-world battery evidence.

Task eligibility: conservative available energy >= task estimate + route-to-service estimate + queued-idle bound + reserve. Initial reserve policy `max(10% usable capacity, uncertainty bound)` is a test parameter, not guaranteed hardware safety. Charge/spare availability must be considered. A worker unable to finish should request reassignment BEFORE reserve is violated. The feasibility gate may reject an unsafe model plan; it must not silently perform all planning while presenting it as model reasoning.

Dock: reserve station, approach, physically align and latch/establish the modeled connection, verify compatibility/status, then apply bounded charge power with taper/thermal limits. Moving away or losing contact stops charge immediately. A charger reservation or a countdown cannot recharge a distant robot.

Battery swap: reserve S1, recipient, service bay, one charged compatible pack and an empty depleted-pack cradle. Recipient sets cargo down, reaches service pose, brakes/isolates main bus and remains supported by a mechanical stand/service supply. S1 unlocks, grasps/removes the old pack, places it into the cradle, grasps/inserts replacement, latches and connects it. Public sensors verify pack IDs and connection. Run a power/motion check before returning recipient to work. Account for external service power separately; the removed pack's residual energy/history remain unchanged. Every physical step and custody transition is journaled. Losing acknowledgment cannot create a second charged pack.

Initial inventory: one installed pack per robot, three spare compatible packs, at least two separate depleted-pack cradles, two robot docking stations, one pack charger and one service bay. Service resource deadlocks must be resolved by reservation ordering and recovery access, not by spawning inventory. Use a pinned synthetic low-energy starting profile to exercise both docking and swap through genuine modeled workload. Do not secretly set SoC after the run starts.

## 5. Wear and repair
Per supported module, maintain dimensionless accumulated wear:
`w_next = w + alpha * (abs(tau)/tau_ref)^p * dt_sim + beta*impact_excess + gamma*max(temp-T_ref,0)*dt_sim`.
Choose and publish coefficients in the demo profile. Ground wear affects real simulated force limits/friction/backlash or grip ability through bounded model changes. Public diagnostics expose measured slip, actuator residual, thermal/effort trends or a test result; the supervisor cannot read hidden wear or future failures directly. A published demonstration may show operator health estimates, clearly not omniscient agent data.

Lifecycle:
- Derating reduces eligible jobs and local control limits.
- Service is generated from diagnostic evidence and policy thresholds, not a script saying 'robot 2 broke at 90 seconds'.
- Repair supports one explicit replaceable gripper/tool module. S1 removes and stages the old physical module, installs a compatible stock module, engages its interface, and performs a diagnostic motion/load test. Old module wear remains in history; replacing it does not repair unrelated drivetrain wear.
- Failed post-repair test keeps the worker in service/hold. No agent `health=100` command exists.
- Irreparable base/chassis fault or exhausted approved repair path moves to retirement after isolation and custody reconciliation. A mobile retiree parks in a quarantine bay; an immobile one gets an explicit supported tow/recovery task or remains isolated with the blocked zone. C3 is already present, commissioned after selfcheck, and takes remaining carrier work.

The canonical scenario's initial wear profile places one replaceable module near its service threshold and one carrier's nonreplaceable module near retirement threshold. Usage causes crossing. Fault-injection tests are separate and labeled. Repairs and lifecycle management are therefore demonstrated under accelerated modeled degradation, not claimed as validated robot lifespan prediction.

## 6. Deterministic invariants
At each physics/control/effect boundary: finite state; no actuator exceeds bound; no object has two exclusive custodians; no pack appears twice; new pack energy comes only from documented initial inventory or charge; charger power requires contact; repair changes only the replaced module; retired workers cannot receive ordinary control leases; equal old command keys never reapply effects; unsafe/unknown effects cannot close construction tasks.

Dump contacts, joint/control histories and scene snapshots when a gate fails. Do not make failure disappear by disabling collisions, increasing unlimited forces, loosening acceptance after a run or editing the expected CAD. All tuning creates a new profile and reruns the affected tests.

## 7. Replacement module binding
Predeclare module bodies, connector interfaces and allowed tool-capability mappings. A physical installation changes the active module association only after alignment/latch/power evidence; rebind the robot manifest and invalidate old capability leases. Do not reparent a distant mesh or silently reuse a removed module's actuator state. Where module exchange uses a simplified connector rather than detailed coupler mechanics, identify that abstraction and test its constraints.
