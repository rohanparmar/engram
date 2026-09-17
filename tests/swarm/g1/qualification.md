# Deterministic owner and authored navigation composition

Status: **deterministic integration qualification only**. This is neither a
LIVE/model run nor G1/SW-13 acceptance. The synthetic mission, source keys,
identities, goal/design hashes and strict Cedar candidate come from the existing
owner test fixture. No operative policy is activated or approved here.

The test drives the actual public `MissionStore` methods against a new owned
PostgreSQL instance, through the authenticated Unix gateway to one long-lived
MuJoCo world. Only C1 receives an action; all seven native bases remain in the
same original authored scene. There is no parallel authority implementation,
fabricated success source, controller alteration, teleport, paused active lease,
or model/provider call.

## Observed result

The final route test passed in 11.12 seconds. Its unchanged ten-second command
lease retained 1.441292833 seconds at terminal report production. Public
odometry measured C1 from `(-3.000019465, -1.999995308)` to
`(0.942897772, -2.000210848)` metres: **3.942917243 m travel** toward the frozen
`work-c1` target `(1, -2)`. The gateway reported actual COMPLETED and retained
the durable opaque terminal cut before the owner could verify the effect.

The owner first received all original ACCEPTED/STARTED/COMPLETED reports but no
public observation IDs. It appended canonical OUTCOME_UNKNOWN and retained
every reservation. Retrying that verification key returned the same UNKNOWN.
A new verification key used 16 admitted original odometry IDs spanning 150
continuous stopped ticks, with maximum gap 10 ticks. It appended canonical
SUCCEEDED and released resources. Both immutable Outcomes remain in history;
public read, rebuild and a newly opened owner agree. Successful Outcome times
equal the original report-production UTC fields, without a simulation-to-UTC
conversion or calibrated actuation-time claim.

Final execution: `01a0acd2-8bf1-7392-86b1-079df567be94`.
UNKNOWN Outcome: `01a0acd2-af3a-79b1-a79b-6a36706d68ed`.
SUCCEEDED Outcome: `01a0acd2-b0c0-7073-b6ca-efde3c3aee84`.
Terminal cut SHA-256:
`37ea525f436a258a18ef1884ba66d3b7eba3ac4d7dcb9dc93850b7a1006ee57a`.

The retained canonical requested Event contains the exact dispatched command,
actual Cedar ALLOW receipt, complete fixture bundle digest and original
Decision. Signed source admission, Decision/outbox commit, report admission,
public CAS reopening, independent public verification and atomic Outcome/task
updates execute through the existing production owner.

## Frozen native inputs

| Input | SHA-256 |
| --- | --- |
| Normalized authored ScenePackage | `9ea05ab8312c2a79331cda81829a39f7ca24b828c60160b47c0ed3c319476bc3` |
| Full static `scene.xml` recipe | `5c3697408d63dc53265befcd29d462da5402b9db7966c1fe9b5c5137bebfdf3b` |
| Compiled native model | `5e7fd0423c35a5eb4970b5a16b657b1cf63d93e3a79a38a5ffb154fac402ee98` |
| Semantic WorldProfile | `652557cecd867388de21a7b643735a9b4299c20373e9b873630c3af5690a3973` |

The existing authored asset qualifier reopens and hashes every package asset,
checks all 22 static boxes against 176 collider vertices, and checks all 42
robot visual geometries and 21 body names against the immutable native visual
description. The visible barrier remains at `(2.5, -2, 0.6)` with half sizes
`(0.15, 0.7, 0.6)`. These checks use the original assets, not a sibling worktree
or replacement floor fixture.

Trusted setup binds canonical robot UUIDs to the seven profile names, C1's
initially registered **navigate** capability/Procedure, and the exact public
`Navigate(work-c1)` request. The test retains the existing fixture task name
`park-first`; its typed operation is navigate. Frozen resources are that task,
the robot, `corridor.alpha` and `zone.work-c1`. Bounds are 5,000 ticks at 500 Hz,
0.6 m/s, ten seconds. The named-zone XY/yaw and binding hash are checked by the
gateway; a model cannot provide a replacement target or grant.

Required public sensors are `C1.odometry`, `C1.proximity.front-left`,
`C1.proximity.front` and `C1.proximity.front-right`. Every raw reading and its
public CAS preimage is retained. The operational stopped predicate uses only
admitted odometry; proximity and motion-path readings remain supporting native
evidence. Private checkpoint arrays never grade success or reach a worker.

## Collection bounds and retained failures

Observe has an independent **20 ms scheduling target** and a 30-second bounded
capture lifetime. Report reconciliation uses a separate authenticated session,
so owner/database work does not block the observation loop. Completion waiting
is bounded to 13 seconds. Native history retains the original execution ID,
report cursors, production clocks and cut hash; the bridge verifies repeated
reports are byte-identical. It never resubmits an action or rebases expiry.

The first serial Observe/Reconcile collector measured a 43.471208 ms gap and
failed an initially overstrict wall-time assertion. Separating the requests
reduced the first successful run's maximum to 22.869875 ms. A later run measured
46.030250 ms at the terminal checkpoint (native sample ticks 4640→4650).
The coordinator explicitly clarified that the earlier 40 ms guidance was a
launcher scheduling target, **not an additional product contract**. The final
test retains every measured wall gap and checks the unchanged normative
maximum **50 simulation ticks**, both for collection and the verifier window.
No simulator, physics profile, lease, verifier tolerance or stopped-duration
bound changed. Final measured wall gap: 22.303834 ms; native gap: 10 ticks.

A separate retained run exposed two distinct odometry IDs at tick 4860 after
request catch-up. The fixture uses tick as its source sequence, and canonical
admission correctly refused the duplicate. All bytes remain retained; window
selection now chooses one original ID per distinct tick, at most 16 of the
owner's 128-ID allowance. No observation content, ID or timestamp is rewritten.
Production admission of multiple sensors per tick needs a proper independent
source sequence; this fixture does not establish that general ingestion path.

Other retained attempts include the initial missing bridge, the expected
missing Initialize operation, and an untrusted mise configuration refusal.
Every owned database and native process from these attempts was shut down.

## Test interfaces and reproduction

`services/hub/tests/swarm_g1.rs` is the sole new Cargo integration entry. It
loads `owner_navigation.rs`, the existing owner fixture and existing Capture
helper. The approved helper additions preserve both old defaults:

- `Fixture::execution_profile_for_skill(url, SkillRequest)` registers the
  matching immutable manifest and Procedure before owner configuration.
- `Capture::start_script(root, directory, identities, script)` selects this
  test-only bridge; `Capture::start` retains the old park capture script.

Use this worktree's pinned `.venv`, the managed tool wrapper and its already
trusted cache. The retained environment receipt names the exact local cache.

```sh
.venv/bin/python -B tests/swarm/g1/test_bridge.py
.venv/bin/python -B tests/swarm/g1/run.py
```

The runner creates a new labeled PostgreSQL container, applies actual
migrations, uses its own `.cache/swarm-cargo-target`, and performs ownership-
checked cleanup. `ENGRAM_SWARM_EVIDENCE_DIR` can select a new empty receipt
directory. Each run captures source bytes/hash, git identity/diff, commands,
stdout/stderr and terminal exits. `private-runtime.root` points to the retained
mode-0700 gateway directory. Role HMAC keys travel only through the bootstrap
FD and are never logged. The native child receives no database/provider
environment credentials.

The public review archive and per-file manifest are adjacent under `evidence/`.
They retain raw synthetic public protobufs, canonical signed Events, clock
observations, command/configuration, source states and all failed attempts.
Opaque checkpoint bytes and gateway SQLite journals remain in the local
private directories; the packet hashes them without exposing native arrays.

The first scoped Clippy run flagged two test-variable names; their rename and
its formatting correction are retained alongside the final passing checks.

Focused checks: actual composition, one native bootstrap/lifecycle test,
all 17 existing DB/native owner cases (5.10 seconds), scoped formatting and
lint. Combined `just fmt`, `just lint` and `just test` belong to the coordinator
and were not rerun here.

The existing synthetic `GatewaySession` fixture assumes `safety_fault=false`.
This is not proof of operative current-safety publication: the coordinator's
separate additive trusted-status work must replace that assumption before a
live launcher can construct an authoritative session. Public HTTP/model tools,
GPU composition, human approval of an exact operative Cedar bundle, full
recovery and campaign acceptance remain outside this slice.
