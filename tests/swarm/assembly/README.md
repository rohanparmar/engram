# Native CAD mate qualification

This bounded SW-15/SW-16 slice uses the accepted original 28 CAD parts and all
96 original final requirements. It adds native mate mechanics, not canonical
custody, an operational verified Outcome, independent final evaluation, six-worker
construction, or G2/LIVE completion. Sources are `source-v1/TASKS.jsonl` SW-15–18
and `source-v1/SIMULATION_AND_SERVICE.md` sections on manipulation and assembly.

`Construction.load` retains the exact frozen Design mates; composition creates
22 inactive compliant site-pair welds using those exact connector names. The
construction identity includes the mates and implementation source. No assembly
body replaces the original parts. The trusted controller accepts an existing
`place` command whose destination is a frozen mate name, checks the installed
part and current held grasp, and derives its target from the observed support
connector and the frozen installed connector. Callers cannot supply a target
pose, body pair, equality index, or weld toggle.

`AssemblyController` validates compiled connector bindings. Its versioned
`engram.swarm-demo/cad-latch.v1` prototype profile requires position <= 2 cm,
orientation <= 3 degrees, relative linear/angular speed <= 0.02 in SI units,
actual part-pair contact >= 0.05 N, and an observed support path to static support.
A continuous 0.25 s observed dwell precedes activation; a gap in sampling resets
that dwell. This compliant connector substitutes for thread-level bolting.
After grasp release, placement still requires 2 s of supported stability.
An installed latch loss or uncommanded activation is a retained fault, never
silently repaired into a successful installation. Cancellation before latching
returns toward the original support; cancellation after the irreversible local
latch effect retains UNKNOWN for reconciliation and does not disable the latch.

Single and paired manipulation share this destination/gate path. Paired high
placement first raises above the installed support before translating, retaining
both real actuators, common bounded motion, measured load limits and release
barriers. The explicit prototype path is not a general collision planner.

`World.mate_observation` returns an immutable `MateObservation` with measured
connector residuals, relative speed, contact force, support and latch flags.
`physical_effect_verified` is always false. These are ideal local connector
measurements; canonical owner, visibility filtering, public sensor uncertainty
and operational verification remain separate work. The private checkpoint
records profile, source identity, dwell/sample state, activated/faulted latches
and observations. Enabled-state restoration is not implemented by this slice.

## Geometry revision and commissioning scope

The original low gantry physically obstructed the 1.10 m rail-to-panel mate:
the raised original panel collided with its own fixed crossbar near 0.99 m.
The retained contact trace demonstrates that failure. Mechanism geometry revision
2 raises the first slide by 0.60 m (0.90 to 1.50 m above the base), putting the
crossbar nominally 1.65 m above the floor. The mast length increases from 1.0 to
1.6 m and mass from 4.0 to 6.4 kg, preserving mass per length; MuJoCo recomputes its
primitive inertia. Downward Z travel extends from -0.8 to -1.4 m to preserve floor
access. Force, speed, acceleration, payload and collision limits are unchanged.
The mechanism profile explicitly requires `geometry_revision: 2`; older geometry
profiles are refused. The frozen CAD design and part geometry are unchanged.

Positive assembly fixtures explicitly commission local workcells before native
compilation. The single fixture starts the original mast upright beside its
original base. The paired fixture starts the original panel on a raised static
staging table beside a support chain commissioned with real contact-gated CAD
latches. Both retain all 28 original bodies/shapes. These fixtures prove the
local actuator/mate path, not autonomous delivery from original loose stock.
The original-stock pickup, rated payload, paired floor handling and stale-cancel
regressions must also pass under the new model/profile identity.

Earlier low table placement trapped the panel against real chassis geometry;
the measured overload was retained as failure. A trial feedforward ramp did not
fix that collision and was removed. No contact exclusions or relaxed force limits
were introduced. Earlier south approach also collided with the installed rail.
A raised table and north approach are explicit fixture changes, not fabricated
successful original-scene evidence.

## Retained evidence

Development logs include missing implementation, unreachable approach, actual
rail/crossbar/chassis contacts, overload, and the dwell-gap red test. Passing
commissioned gate tests cover distant stock, 4 cm offset, 0.12 rad rotation,
missing support, wrong part/mate/worker/binding, interrupted dwell, latch loss and
uncommanded activation. Native single placement exercises supported release,
early cancellation, cancellation after latching and latch-loss UNKNOWN.

Optional compressed traces record every 100 native ticks: all qpos/qvel/qacc,
controls, actual actuator forces, equality states, controller checkpoint and all
contacts involving the four original solar-01 bodies. Fault samples are recorded
additionally. They are restricted evaluator evidence, not agent observations or
a claim to retain every solver step. Exact compiled XML and binding identities
accompany each commissioning trace. Frozen command receipts, source hashes,
terminal results and trace checksums are required before claiming qualification.

Root fmt/lint/test, independent two-axis review, canonical gateway activation,
original-stock navigation/transport, all remaining mates and complete assemblies,
public inspection, restart recovery and full-demo acceptance remain coordinator
or subsequent-slice work. No partial native test is labeled full SW-16 completion.
