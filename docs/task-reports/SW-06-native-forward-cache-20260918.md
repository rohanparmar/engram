# SW-06 native forward cache: bounded throughput correction

Status: component implementation and differential evidence; independent review and
root gates pending. Branch `task/SW-06-native-throughput`, base `574752d5`.
Source: campaign `source-v1/TASKS.jsonl` SW-06 and
`source-v1/SIMULATION_AND_SERVICE.md` §§2/6. Coordinator explicitly assigned this
bounded follow-up, separate from PR264. No LIVE or policy activation.

## Diagnosis and change

The exact full-v5 World took 9.298 wall seconds idle and 8.997 navigating for
2,000 native ticks (4 simulated seconds), after 500 warmup ticks. cProfile
attributed 4.120s to `mj_step` and 4.083s to the final `mj_forward` of 9.504s
profiled execution. Actual finite PD control updates caused manipulation's
combined controls/equalities flag to invalidate the existing cache every tick.

World now distinguishes controls from cached native inputs: equality activation,
position, velocity, activation, applied forces and actuator force ranges. Changes
to those inputs require the full pipeline, including service latch transitions
across all controller hooks. Changed controls use the existing `mj_step2` path.
External callbacks still disable reuse. The final forward, native state checks,
matched work capture, end-contact sampling, wear derating, dt, implicitfast,
profile/model bytes, force limits and observations remain intact.

[MuJoCo 3.13.0 primary implementation](https://raw.githubusercontent.com/google-deepmind/mujoco/3.13.0/src/engine/engine_forward.c)
lines 1833–1858 recompute actuation, acceleration, constraints and acceleration
sensors, then use implicit integration for implicitfast. Its SHA256 is in the
receipt. Position/velocity stages can be retained only while their inputs remain
unchanged. No engine code is copied into Engram.

## Observed evidence

The receipt and exact raw logs/scripts/profiles are under
`docs/campaigns/swarm-demo/evidence/native-throughput-20260918/`.

- RED: 20 ticks repeated collision stage 40 times; corrected path executes it20.
- Final four native tests PASS, 24.140s. At every one of 1,000 ticks, an independent
  full-pipeline World is compared with optimized World: settling, original named
  navigation and actual C1 lift. Predeclared pose/velocity absolute bound1e-9,
  force bound1e-7, zero relative tolerance; contact identities/distances/frames,
  public World/mechanism snapshots and energy match exactly. Equality/applied
  force changes and external callbacks require fresh full dynamics.
- Explicit synthetic wear composition: 250 ticks compare native state/forces,
  changing force limits, wear checkpoint and energy exactly. This separate
  composition does not alter the installed full-v5 tuple.
- Existing physics World tests: 15 PASS, 6.976s. Focused Ruff format/check and
  `git diff --check` PASS. Direct managed `mise exec ruff` was unavailable;
  used existing shared physics venv Ruff without environment mutation.
- Final unprofiled measurements on identical tuple: idle6.971s and navigation
  6.231s for4sim s, versus9.298/8.997 baseline: approximately25%/31% less wall
  time (1.33x/1.44x throughput). Navigation remains STARTED; this is not route
  completion. Single short probes on a shared host, not statistical benchmarks.

Final profile SHA256 `df6ad818f8d6192f48cf0ca8f766adedda9de2c3b748f0a20c641924c5460a31`;
model SHA256 `5a63df51dab1bbffdc1a4e035d9be817bad40d45525f44e93a8f0681945e2751`.
The exploratory optimized profile predates the final force-range cache guard;
only `final/` timing and final test/source hashes qualify this source.

## Remaining limits

No whole-route, pickup/place/service transition completion, signed owner Outcome
or LIVE qualification was run here. Invalidation is directly fault-tested;
existing frozen model structure remains owned and immutable. New native input
mutators must join the invalidation contract. Root fmt/lint/test were not run
in this bounded lane and remain mandatory before merge. Independent Spec and
Standards review requested after freeze. This improvement does not establish
that a >=5,817 simulated-second route fits the deadline or LIVE budget. Rollback
is this isolated commit; no asset, protocol, policy or generated-file changes.
