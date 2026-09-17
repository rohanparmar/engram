# SW-21 commissioned physical pack exchange

This is a native component qualification against SW-21 and
`source-v1/SIMULATION_AND_SERVICE.md` section 4. The coordinator assigned this
bounded objective while canonical dependencies remain incomplete. It is not
full SW-21, A14, mobile service, or LIVE acceptance.

The public native seams are the finite `commissioned_cell` recipe,
`BatteryService` command/status/connector observations, and EnergySystem's
trusted service-owner accounting methods. No model tool, HTTP endpoint, policy
or generated protocol can invoke these service methods.

## Disclosed commissioning setup

The original seven robot bodies retain their actual wheel/mechanism actuators.
C1 is compile-time anchored; the other six have explicit commissioning stand
welds. The side bay is a static stand fixture assigned to C1, not a qualified
mobile body-mounted battery interface. The robots did not navigate to this
stand or acquire an observed stand lock. That integration remains pending.

Ten distinct dynamic packs are composed before compilation: seven assigned
bay packs and three spares. Each uniform synthetic box is 0.24 × 0.16 × 0.12 m,
4 kg, with native primitive inertia. Every pack has a free joint, physical
collision geometry, a top grasp frame and predeclared inactive S1 grasp
connector. Seven initial bay latches bind their assigned packs; replacement
latches are inactive until observed alignment/contact and placement. Two
separate depleted cradles are present. No object, pack charge, or stock appears
after initialization. This fixture does not include the campaign's charging
stations or pack charger, which remain separate components.

The source-pinned layout places C1's bay at (0.90, -0.22, 0.41) m, the selected
spare at (0.90, 0.22, 0.41) m, and depleted cradles at x=1.25, y=±0.22,
z=0.41 m. Bay/cradle support top is z=0.35 m. These are commissioned initial
poses, not runtime state setters. An earlier x=0.55 m cradle was outside the
arm's actual reach; its failed run is retained. Geometry was corrected and
rerun without expanding actuator bounds or disabling collision geometry.

All ten packs have synthetic capacity 500 Wh, health fraction 1, 48 V and the
same declared compatibility. C1 starts with 12 Wh, the six other assigned packs
with 300 Wh, and each spare with 450 Wh. Robot idle/auxiliary loads are 20/5 W,
actuator efficiency 0.8, energy multiplier 1, and external isolated service
power is capped at 500 W. This is a deterministic low-energy fixture, not a
hardware battery or lifespan claim.

## Observed sequence

1. Check C1's fixed commissioning stand, initial pack contact/latch, free tool,
   finite charged compatible spare and empty selected cradle. Isolate the
   recipient pack bus and account service-supply draw separately.
2. Unlatch the old pack and observe real support. Existing S1 control approaches,
   contacts, grasps and lifts the actual 4 kg body. Journal attachment at its
   control boundary, then physically place and release it into the depleted
   cradle. Pending placement becomes staged only after the existing two-second
   supported-release verification.
3. Physically pick up the existing spare and place it in C1's stand bay. Before
   enabling its predeclared latch, require ≤2 cm position residual, ≤3° angle,
   ≤0.02 m/s and rad/s speed, actual contact and supported weight. No arbitrary
   runtime target pose or remote weld activation is exposed.
4. Connect the replacement's existing energy history, then run an actual C1
   lift to 0.05 m and return to 0 m under replacement power. Continuous latch
   loss fails UNKNOWN and isolates the bus. Completion requires both native
   motion checks. No successful countdown substitutes for physical work.

An installed latch can carry some pack weight, so post-latch contact-switch
qualification uses >0.05 N contact rather than requiring the support to carry
half the weight. The pre-latch supported-placement requirement remains in
force. The retained failed attempt had incorrectly applied the pre-latch
half-weight test after the latch took load; no manipulation tolerance changed.

The local controller journals every detected grasp, release, pending placement,
connection and phase transition. Exact command retries return retained status;
changed commands conflict. Interrupted handling stays UNKNOWN and requires
recovery. These in-memory journals and exported cuts are **not durable database
custody transactions**. The cut includes native integration state, command and
controller/energy state, source/profile identities and compiled-model digest;
no restore/resume implementation is claimed.

## Evidence and results

Implementation/test pin: `4ea6441b8216e7c00052ce59f0e215b6a7101201`.
The adjacent manifest records exact commands, source hashes, artifacts and
failed/passing logs. The final trace retains every native step from command
acceptance through completion (16,031 rows), including both pack poses, S1
joint position/velocity/effort, tool load, pack energy and service supply.
All tracked individual artifacts are below 5 MiB. The intermediate trace is
retained diagnostic history with no captured source pin; it is not final-tuple
qualification evidence.

- Seven battery/service tests plus 15 existing energy tests passed in 15.282 s.
- Thirteen existing charging tests passed in 5.409 s.
- Additional exact connector/custody positive check passed in 6.569 s.
- Ruff and diff whitespace checks passed.
- Positive exchange completed at tick 16,531, or 33.062 simulated seconds.
- Old pack residual remained exactly 11.993055555555621 Wh after isolation.
- External service supply delivered 0.20645833333335395 Wh; it was not credited
  to any pack. Replacement draw was 0.016864564523843058 Wh, including physical
  postcheck; S1 draw was 0.23950634673360308 Wh.
- Maximum observed S1 tool-force magnitude was 49.6832 N. Peak axis efforts were
  approximately (6.3221, 4.5251, 64.5644 N; 0.7575, 0.7670, 0.0085 Nm), within
  unchanged qualified bounds. Pack payload is 4 kg; S1's profile rating is 5 kg.
- Negative checks cover incompatible pack denial before effects, injected latch
  loss during postcheck, controlled cancellation after actual grasp, unavailable
  isolated-pack telemetry, invalid custody transitions, exact retry and changed
  command rejection. Ten identities remain; pack history is not reset.

Pending: full World/mobile bay/observed service stand integration, canonical
reservations and service/custody transitions, independent Outcome verification,
full inventory planning, crash/lost-ack reconciliation across durable restart,
full regression/review at the coordinator checkpoint, campaign acceptance and
LIVE. Default World/G1 has no battery-service integration or activation here.
