# Native CAD mate qualification

This bounded SW-15/SW-16 slice uses the accepted original 28 CAD parts and all
96 original final requirements. It adds native mate mechanics, not canonical
custody, an operational verified Outcome, independent final evaluation, six-worker
construction, or G2/LIVE completion. Sources are `source-v1/TASKS.jsonl` SW-15–18
and `source-v1/SIMULATION_AND_SERVICE.md` sections on manipulation and assembly.

`Construction.load` retains the exact frozen Design mates; composition creates
28 inactive compliant site-pair welds using those exact connector names. The
construction identity includes the mates and implementation source. No assembly
body replaces the original parts. The trusted controller accepts an existing
`place` command whose destination is a frozen mate name, checks the installed
part and current held grasp, and derives its target from the observed support
connector and the frozen installed connector. Callers cannot supply a target
pose, body pair, equality index, or weld toggle.

`AssemblyController` validates compiled connector bindings. Its versioned
`engram.swarm-demo/cad-latch.v2` prototype profile requires position <= 2 cm,
orientation <= 3 degrees, relative linear/angular speed <= 0.02 in SI units,
actual part-pair contact >= 0.05 N, and an observed support path to static support.
A continuous 0.25 s observed dwell precedes activation; a gap in sampling resets
that dwell. This compliant connector substitutes for thread-level bolting.
After grasp release, placement still requires 2 s of supported stability.
An installed latch loss or uncommanded activation is a retained fault, never
silently repaired into a successful installation. Cancellation before latching
returns toward the original support; cancellation after the irreversible local
latch effect retains UNKNOWN for reconciliation and does not disable the latch.

The resumed profile uses a 0.5 m rotational residual scale and constant 0.9999
native weld impedance to retain the original released rack trays. Motor limits
and acceptance thresholds are unchanged. The [resumed qualification](../../../docs/campaigns/swarm-demo/assembly-resume-20260917.md)
records the sag/jitter diagnosis, full-structure diagnostic and remaining
construction-trajectory work; historical geometry-v2 results below remain tied
to their original source/profile.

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

## Frozen geometry-v2 qualification, 2026-09-17

Implementation is `2f4aa1f4` with the separate World accessor `b03e5665`, based on
`fed83bfd`. Profile raw SHA-256 is
`e1055f863c2f16b607360e159743d39ad8ebebb8a29d6d90fb3039153210bc98`.
The exact pre/post source hashes and command environments are retained in
`evidence/final-geometry-v2/`; all source bytes were unchanged during each run.

- Assembly: 13 tests PASS in 447.106 s, including actual paired high panel
  placement, single supported release, early cancellation, post-latch UNKNOWN,
  latch-loss UNKNOWN, alignment/contact/support/dwell and binding refusals.
- Mechanism/World/cooperative/construction regression: 35 tests in 652.597 s;
  34 PASS and one incorrect new test count failed (expected 22 mates; the exact
  frozen Design has 28: 12 solar and 16 rack). The implementation already
  composed all 28. Correcting only the assertion and documentation, the native
  connector test PASS in 1.328 s. The failed receipt is retained; the entire
  35-test command was not rerun after that test-only correction.
- Original floor pickup, all three rated arm payloads, side grasp, blocked
  approach, paired floor handling, stale single/paired cancellation and World
  integration passed under the new geometry. The blocked-contact test's
  observation window now includes its existing stop sequence; command duration
  and physical guards remain unchanged. The side-grasp fixture explicitly uses
  a longer 22 s command budget for the additional vertical travel.
- Scoped Ruff format/check and Git whitespace checks passed. Whole-root gates
  remain with the coordinator.

At native dt 0.002 s, single mast pickup ran ticks 500→5336 (9.672 s) and
placement 5400→9535 (8.270 s). Paired panel pickup ran 1000→7789 (13.578 s),
placement 7800→27213 (38.826 s). Early mast cancellation ran 5400→7983
(5.166 s); post-latch cancellation and injected loss retained UNKNOWN at 8400.
`native-command-timings.json` records terminal ticks for every traced command.
Walltime is measured per suite; individual command walltime was not separately
instrumented. No 10 s canonical lease is inferred to cover these operations.

Large gzip trajectories are stored as lossless chunks no larger than 4 MiB.
Each manifest gives ordered filenames, chunk hashes and the original gzip hash;
concatenation was checked byte-for-byte before packaging. Model XML, binding
metadata and all sampled trajectories remain available. Development logs are
historical diagnostics and do not claim the final source identity. The archived
runner reproduces the command construction; use a new evidence destination for
any future run rather than appending to these frozen trajectories.

Independent review subsequently found the World accessor lacked the existing
health guard; the coordinator fixed it separately in `a97ecbe7` with a native
fault red/green check. The receipts here truthfully identify the earlier accessor
source; integrated corrected-tuple qualification remains with the coordinator.
