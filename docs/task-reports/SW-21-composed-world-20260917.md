# SW-21 construction/service/charging composition — 2026-09-17

Status: bounded native integration, not canonical task or full-demo acceptance.
Coordinator assignment composes the original construction scene with mobile
service and finite charging before further module-repair work. Sources:
`docs/campaigns/swarm-demo/source-v1/TASKS.jsonl` SW-06/SW-20/SW-21 and
`SIMULATION_AND_SERVICE.md` energy/service requirements. No LIVE or policy change.

## Frozen installed tuple

`sim.composition.construction_service_components(profile_digest)` accepts only
one installed hash and returns trusted World constructor arguments, never a
caller path or runtime pose. The new `construction-service-v1` manifest pins
all five input files, original static scene, mechanisms-v3 and CAD manifest.
The 28 original stock poses, CAD shapes, identities, masses and tolerances are
unchanged. Only C1/S1 initial robot positions are explicitly authored for the
service approach. All seven robots remain physical; C3 stays parked.

The same World contains ten 4 kg packs (seven installed, three finite spares),
two depleted cradles, two robot docks, one stationary pack charger and one
mobile service stand/bay. The spare-2 cradle is also the physical charger;
charging does not spawn a pack or replace its energy/history. The old service
v1/v2 assets and legacy charging/energy profile digests remain unchanged.

World derives pack energy inventory from actual authored actuator names before
charger composition, then checks a supplied combined profile against exactly
that inventory and robot power. Only the explicit v3 battery layout may select
combined charger declarations. Joint/actuator ownership is still checked in
the compiled model. No postcompile replacement of the supplied energy profile,
unaccounted actuator bypass, collision disable or hidden preassembly exists.

The new pack charge ports are actual conductive geometry on the same free pack
body. Their 1 g mass is subtracted from the existing body geometry, preserving
4 kg total. Uninstalled packs charge only on start-and-end native contact and
bounded linear/angular motion. One finite charger admits one contacting pack;
multiple contacts fail closed to no charge. Installed packs cannot use this
path. The same energy integration applies existing SOC taper, temperature
cutoff/derating, loss, capacity and finite power bounds. Pack charging uses
500 W maximum and 90% efficiency; robot docks retain 2400 W limits. Contact
loss immediately stops charge in that boundary. This is a local fixed charger,
not a new model command or operative policy capability.

## Observed pre-freeze evidence

Managed commands use root Engram tool cache/mise and the existing native venv
without mutation, with `PYTHONPATH=.:python:gen/python`. RED combined World first
rejected the new profile, then physical port mass and robot-dock enumeration
exposed integration errors. Pack charger tests first failed on its missing
public type. All diagnostic logs are retained as exact compressed bytes.

- Original stock/ten packs/seven robots/two docks/one charger: native 500-tick
  integration and negative inventory mutation checks passed.
- Complete mobile exchange in the same construction World passed: 1 test,
  319.372 s wall, completion tick 38134 / 76.268 simulated seconds. Old pack
  retained 11.782411390486375 Wh; replacement powered departure. Concurrent
  spare-2 charging supplied 5.051764598668738 Wh and stored 4.5465881388033 Wh.
  This diagnostic run preceded the final additional stopped-pack gate; final
  fixed-source execution is separately recorded rather than assumed.
- Installed composition, pack charging, existing energy/charging and stand
  regressions passed 34 tests in 12.165 s. The legacy digest test now compares
  against the actual fixed pre-composition hash from f6a99f57 instead of
  reconstructing a changing dataclass shape.
- Additional real-native moving-pack, double-occupancy, disconnect, hot-pack
  and incompatible-pack charger cases pass. Ruff and diff checks pass.

Full root fmt/lint/test and independent reviews are coordinator-owned and
pending integration. No claim of loaded construction success, native final
CAD acceptance, canonical battery-service Outcome, worker handoff, checkpoint
restore, wear/module repair, LIVE concurrency or operational deployment.
Existing construction zones are retained; later transport-zone qualification
must be explicit. The loader is available for exact opt-in gateway integration;
this change does not modify the existing native registry or launcher defaults.

The final tuple additionally declares seven named original-stock transport
waypoints supplied by the assembly lane: stock-panel-A1, stock-panel-L1,
stock-retreat, stock-face-east, worksite-south, worksite-face-north and
solar-01-approach. They are frozen candidate destinations, not an assertion of
collision-free paths, loaded turns, full route qualification or dispatch
approval. At receipt only pickup and straight retreat had native evidence;
the loaded turn was still under diagnosis. Stock part poses remain identical.

## Mounted-pack ownership integration

Ordinary robot contact classification previously counted the actual latched
battery/bracket as an external collision. New read-only native ownership accessors
require the currently installed physical pack and energy custody, exact compiled
bay/pack site and body/equality bindings, active weld, fresh pose/relative speed
and actual bracket contact. Only that exact geometry pair is internal; unrelated
packs and robot/cargo contacts remain obstacles. Active ordinary drives stop
UNKNOWN with zero wheel control on fresh mount loss. Service-isolated recipients
are explicitly excluded from powered-mount expectations. No all-pack exclusion.

RED: two missing-accessor tests failed in 9.442 s. GREEN: the two actual native
World tests passed in 18.390 s, including real unladen motion, lost active latch,
wrong compiled connector binding and lost physical contact. The separate loaded
transport lane consumes these accessors for its footprint/contact safety checks.

## Frozen-source qualification

Source 3cbfd081 completed all 51 composition, native mobile exchange, legacy
anchored exchange, stand energy, charging and energy tests in 451.670 s (exit 0).
The original-stock combined World completed at tick 38134 / 76.268 simulated
seconds. Old pack retained 11.782411390486375 Wh; the replacement supplied
0.13301581597849446 Wh for postcheck/departure. Concurrent spare charging
received 5.047976667566414 Wh, with 0.5047976667566394 Wh conversion loss.
Exact logs, failed diagnostic attempts, final native model/state and metadata,
command, source hashes and compressed-byte receipts are retained under
`tests/swarm/composition/evidence/qualification.json`. This is physical component
qualification; the canonical signed service Outcome remains a separate slice.
## Contact-sampling performance correction

The full-scene diagnostic attributed 6.034 seconds of the 1000-tick profile to
constructing every physical contact pair twice per tick. Charging consumes only
registered connector pairs. Native vector views now validate every distance for
nonfinite values, then materialize that exact subset once at each boundary.
Matched work and the existing final forward remain unchanged.

A real combined World differential test first failed on the missing filtered
seam, then passed against the complete contact-set reference, including a
nonfinite unrelated contact that must still fail closed. All 33 focused energy,
charging and contact tests passed in 7.512 seconds. Ruff checks passed. Exact
logs/hashes are retained in `contact-sampling-receipts.json`. The new diagnostic
spent 0.051 seconds in 2000 contact samples; total 1000-tick profiled wall time
was 4.605 seconds, dominated by native step/forward. Concurrent host load makes
these diagnostic timings unsuitable as a general benchmark or real-time claim.
