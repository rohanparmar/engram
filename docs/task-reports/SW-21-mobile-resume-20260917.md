# SW-21 mobile physical battery exchange — resumed 2026-09-17

Status: native component qualification; canonical SW-21 remains IN_PROGRESS.
The coordinator assigned this bounded physical slice under the user's resumed
full-demo objective, despite incomplete canonical task dependencies. Source:
`docs/campaigns/swarm-demo/source-v1/TASKS.jsonl` SW-21 and
`SIMULATION_AND_SERVICE.md` section 4. No LIVE calls or policy activation.

## Native behavior

`World.submit_battery_exchange(ExchangeCommand(...))` now drives the explicit
`mobile-service-v2.json` fixture through the existing World physics/energy loop.
C1 and S1 remain free dynamic bodies with finite original actuators. C1 drives
from x=-0.8 m to the service pose, raises its empty forks, and parks above two
lowered stand rails. A predeclared 20 kg stand moves on a 4 mm prismatic joint
with a 1000 N actuator bound; observed support >=300 N, alignment, stopped
motion and dwell precede its stand latch. There is no compile-time robot anchor.

S1 physically removes the original 4 kg body-mounted pack, stages it in the
empty depleted cradle, grasps the existing replacement, inserts/releases it,
and enables its predeclared bay latch after supported placement. Fresh actual
bay-bracket contact and relative connector motion are required after latching;
static shelf contact is independently required for supported placement. A
0.2 mm declared compliant contact preload represents the electrical/mechanical
connector touching under its latch. Power connection waits for stable observed
latch contact. C1 then performs a real lift and return under replacement power,
raises the fork for clearance, lowers/releases the stand and drives 0.8 m away.
Only that last phase returns COMPLETED; command completion is not canonical
Outcome verification.

The v2 profile records changed finite stand/cradle geometry, solver convergence
(200 iterations, tolerance 1e-10), and explicit predeclared stiff connector
impedance. Constraints remain within the original alignment/low-speed gates;
no collision exclusions, unlimited actuator force, runtime pose mutation,
teleport, inventory spawning or tolerance expansion was used. Legacy mobile-v1
and anchored commissioning profile files remain unchanged. Mechanisms remain
on the existing e1055f86 profile; adoption of the assembly lane's new mechanism
profile requires separate qualification.

One retained command owns C1/S1 and the selected finite pack/cradle until
completion; UNKNOWN retains exclusion. Changed-key payloads conflict, exact
retries return retained status, and the fixture cannot start a second exchange.
Incompatible inventory is rejected before motion. Controlled cancellation and
lost latch/contact retain UNKNOWN and do not consume another spare.

EnergySystem explicitly binds only the named stand actuator to bounded external
power, retaining rejection of unaccounted actuators. Matched native work is
sampled before the existing final forward. Stand power, isolated recipient
power, S1 draw and all ten pack histories remain separate. Empty extension
fields preserve legacy EnergyProfile digests. No regeneration/protocol change.

## Observed evidence before source freeze

Managed environment: `ENGRAM_TOOL_CACHE_DIR=/Users/rohanparmar/Desktop/engram/.cache/engram-tools`,
`ENGRAM_MISE_ROOT=/Users/rohanparmar/Desktop/engram/.cache/mise/macos-arm64`,
`PYTHONPATH=.:python:gen/python`; `.venv` points to the preexisting native
physics environment and was not mutated. Commands are relative to this worktree.

- RED: `./scripts/mise.sh exec -- .venv/bin/python -B -m unittest tests.swarm.mobile_service.test_mobile_service.MobileServiceTests.test_mobile_recipient_exchanges_then_departs_under_replacement_power`: missing World seam, then real stand-entry collision, ramp traction loss, obstructing spare cradle/bracket, transient stand/contact errors, unreachable spare, premature completion and departure deadband. Failed diagnostic logs are retained; draft profiles were not qualified releases.
- RED: incompatible inventory admitted before movement and pre-stand cancellation returned EXECUTION_IDENTITY; both now pass.
- `./scripts/mise.sh exec -- .venv/bin/python -B -m unittest tests.swarm.mobile_service.test_mobile_service`: 6 tests PASS, 81.111 s, including lost native latch, physical contact loss despite active latch, and interruption after actual old-pack grasp.
- Final expanded positive test at the same public seam: PASS, 23.063 s. Completed tick 37831 (75.662 simulated seconds). Both packs exceeded z=0.719 m during real handling; original residual remained exactly 11.782809838070026 Wh after isolation. Stand draw 0.0002257024399819149 Wh and isolated recipient draw 0.18905567138789434 Wh were separately accounted. Ten identities remained and conservation assertion passed.
- Named stand accounting, legacy digest and early cancellation checks: 3 PASS, 0.032 s.
- Ruff format/check and `git diff --check`: PASS on changed surfaces.

Post-freeze exact source/hash artifacts and legacy regression results follow in
an evidence-only commit. Root fmt/lint/test and independent review are owned by
the coordinator and not claimed here.

## Remaining required work

This is one named native mobile component, not a full construction scene or
canonical service acceptance. Pending: canonical joint reservations and service
job/asset custody transactions, signed public observation admission and separate
Outcome verification, durable crash/restore and cross-restart lost-ack
reconciliation, routing/queue/inventory planning, other recipients/spares,
repair/retirement, combined profile qualification, full regression/review, and
campaign LIVE/held-out acceptance. Local journals and native checkpoint exports
are evidence cuts; no restore implementation is claimed.

## Fixed-source qualification and review closure

Implementation `45532e553a01891c7361cff2c08b3b37f4cf7bd4` passed 43 tests
in 83.177 s (exit 0): mobile service, stand energy, legacy battery exchange and
service energy, energy, charging boundaries and World charging. Formatting-only
`40b2524d56395bcdbcee1513878237665b5f1e1f` freezes profile SHA-256
`32fbe89f00fc4c2c95db964f5b5a3b70f7f5ff4420375bc5b11492ccb0c33917`;
its traced positive passed in 38.439 s, at the same tick 37831.

Independent Spec review identified missing fresh physical stand support during
DEPARTURE_CLEARANCE. A native fault moves both support rails away while leaving
the stand equality active. RED: exact clearance stage remained active instead
of UNKNOWN (1 failure, 21.283 s, exit 1). The guard now requires the same fresh
stand contact/alignment/stopped reading as EXCHANGE. GREEN: fault regression
and complete positive both passed (2 tests, 43.642 s, exit 0); completion and
energy values remained unchanged. An earlier fault at POSTCHECK_PASSED passed
because that status still belongs to EXCHANGE; that diagnostic is retained and
is not presented as the reproduced bug. Ruff formatting/check and diff checks
pass. Full root fmt/lint/test remain coordinator-owned; this is native component
evidence, not canonical task completion or full-demo acceptance.
