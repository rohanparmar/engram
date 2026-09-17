# C1 authored-worksite gateway navigation qualification

Status: **native physics/transport qualification only**. The existing gateway
moved C1 through the original authored worksite and retained public sensor
evidence, original report clocks and a durable terminal cut. This does not prove
a canonical Decision/Outcome, LIVE model execution, GPU presentation or G1.
The harness supplies synthetic test identities and grants; the real launcher
must obtain those from the trusted canonical owner.

No World, controller, gateway runtime, profile, robot, CAD or asset source changed.
The new integration harness exercises the public private-socket seam; it does
not assign qpos, disable collision, substitute a timer for completion or read
native state to grade travel. Its separate cut audit checks export lineage only.

## Frozen inputs and coordinates

The native source is `f0931a819d8232bb2d6039327a2616ed03d0932f`.
The immutable authored assets were extracted from Git objects at integrated
`d958998acfdd2ed0171d5fb6bd9d8a6b3f6ec5e0`, under
`demo/swarm/assets/authored-worksite-v1`. The qualification branch does not carry
duplicate asset sources or import runtime code from another worktree.

| Input | SHA-256 |
|---|---|
| Imported canonical ScenePackage | `9ea05ab8312c2a79331cda81829a39f7ca24b828c60160b47c0ed3c319476bc3` |
| Source pretty-printed `scene-package.json` | `e42db6a1c2b8364777116a8a5678423f992e5f8233587cdaed141195dcb9fdeb` |
| Static `scene.xml` | `5c3697408d63dc53265befcd29d462da5402b9db7966c1fe9b5c5137bebfdf3b` |
| Compiled native MJCF | `5e7fd0423c35a5eb4970b5a16b657b1cf63d93e3a79a38a5ffb154fac402ee98` |
| Frozen WorldProfile | `652557cecd867388de21a7b643735a9b4299c20373e9b873630c3af5690a3973` |
| Collider GLB | `cccc9ef405d0e395184c2b3a8bd21da4042d438a5394b1a91017e7270de8d9b6` |
| Robot GLB | `d0cea70a1d1dc9fcbe3c4f3adcfc2777c47401f275ef277eb28bdd17ebb8590d` |

The ScenePackage digest uses the asset importer's sorted compact JSON plus final
newline. It is distinct from the raw source file digest. All seven manifest
asset lengths/hashes are checked before starting the native process.

The harness compares all 176 collider mesh vertices with the 22 XML boxes, with
only a 1e-6 m tolerance for glTF float32 storage. The collider node's explicit
scene-to-view rotation matches the ScenePackage. All 42 robot GLB geometry
records and all 21 body names match frozen native visual metadata, including its
model/profile/recipe hashes. Presentation frames carry that same body roster.
This is numerical asset agreement; no new GPU visual acceptance is claimed.

C1's frozen start is `(-3,-2)` m, and native `work-c1` is `(1,-2)` m at yaw 0.
The authored barrier is centered at `(2.5,-2,0.6)` with half extents
`(0.15,0.7,0.6)` m; its near face is x=2.35 m, beyond the target. `work-c1` is a
native profile target, not a ScenePackage `work_zones` label; the coordinator
must preserve that explicit mapping. C3 remains the parked spare.

## Observed result

Both retained actual-process attempts passed. The final run used pinned Python
3.12.13, MuJoCo 3.13.0 and NumPy 2.5.3 on macOS arm64; the complete source tuple
is retained in receipt 37 and the native cut.

| Final run measurement | Observed value |
|---|---|
| C1 displacement | 3.942981419 m |
| Start XY | `(-3.000017845,-1.999995312)` m |
| Final XY | `(0.942963574,-1.999980380)` m |
| Execution duration | 4230 ticks; 8.4445535 s between original report-production observations |
| Lease margin at terminal report | 1.476023834 s |
| Peak sampled speed | 0.608788616 m/s |
| Final sampled speed | 8.4863e-11 m/s |
| Final front proximity | 1.407036813 m |
| Public evidence | 864 readings from four named sensors |
| Continuous stopped interval after terminal | 180 ticks; maximum sample gap 30 ticks |
| Original report cursors | 1 ACCEPTED, 2 STARTED, 3 COMPLETED |
| Terminal cut | 116903 bytes; `72ed9a77a4b96703c83865ce067db7e70eed371d0c831ea76d9437297c21aae4` |

The positive predicates require displacement >3.8 m, final distance <=0.06 m,
heading error <=0.06 rad, speed <=0.025 m/s and absolute yaw rate <=0.06 rad/s.
At least 100 continuous stopped ticks must remain covered by real observations.
The final front ray must intersect the authored barrier; C3 drift must remain
below 0.02 m. Changed scene bytes with the original hash are rejected before
successful Initialize. Exact Execute retry returns original report history.

All reports retain the original execution/boot and positive, strictly ordered
monotonic observations; UTC is nondecreasing, uncalibrated report-production
time. A fresh authenticated Hello follows the terminal report. The cut hash,
compiled model, configuration, command, exact tick and original report preimage
agree. No tick-to-UTC or physical clock-accuracy claim is made.

## Trusted launcher and evidence collection

Use the existing [gateway bootstrap/client boundary](gateway-qualification.md#integration-boundary).
Initialize seven canonical UUID-to-profile robot mappings, the four frozen
scene/profile/model digests above and the exact XML bytes. For this route bind
C1 to `navigate(destination_zone="work-c1")`, target `(1,-2,0)`/xyzw `(0,0,0,1)`,
max speed 0.6 m/s and max duration 5000 ticks. Resources include the sorted exact
`task.<task-name>`, `robot.<canonical-UUID>` and `zone.work-c1` set. Procedure and
manifest hashes, identities, decisions and fences come from the trusted owner.

Allow initial passive settling before taking a fresh authenticated gateway
clock. Commit the canonical command once with duration 10,000,000,000 ns and
deadline `observed_gateway_monotonic_ns + duration`, then send those exact bytes
to operator Grant and driver Execute. The observed margin is not permission to
extend a delayed lease; delay consumes it and must fail closed when expired.

Collect Observe on a trusted background loop targeting 40 ms, independently of
model latency. Each reading is valid for 50 ticks (100 ms); reject gaps rather
than filling them. Required registered AVAILABLE capabilities are exactly
`C1.odometry`, `C1.proximity.front`, `C1.proximity.front-left`, and
`C1.proximity.front-right`, with matching odometry/proximity modalities.
Retain each complete RobotObservation and its hash-checked CAS preimage.

Reconcile using the original execution ID. Keep every distinct original report,
including STARTED; never replace an execution ID or rebase its deadline. The
gateway bounds one history reply to 32 executions/512 reports. Keep collecting
through at least 150 ticks after COMPLETED, and choose <=128 exact odometry IDs
covering a continuous stopped interval for owner verification. Proximity remains
public supporting evidence; it is not an odometry sample. Obtain fresh current
gateway time before verification. A candidate verification profile can use the
unchanged physical thresholds above, 100 stopped ticks and an explicitly frozen
freshness bound; this test does not configure or approve that canonical profile.

Preserve `artifact_root/evidence/<sha>.pb` and
`artifact_root/checkpoints/<sha>.bin` until the owner has admitted and verified
the original execution. Full poses stay on the separately credentialed
PRESENTATION path. Private cuts and the adapter journal never enter worker
context. The test's private runtime roots are retained with the evidence and
its child process exits cleanly; bootstrap secrets are never written to receipts.

## Reproduction and retained checks

On a checkout containing the authored assets:

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python:gen/python \
  .venv/bin/python -B tests/swarm/gateway/qualify_authored.py \
  --output .cache/swarm-evidence/authored-navigation/new-attempt
```

`--asset-root` accepts the exact previously extracted asset directory. An output
directory must be new; prior attempts are preserved. Receipt 36 retains the
first native run; receipt 37 retains scoped Ruff lint/format and the final native
run (10.010 s command wall time, exit 0). The
[public evidence archive](https://github.com/rohanparmar/engram/blob/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/tests/swarm/gateway/evidence/authored-navigation-20260917.tar.gz)
and [hash manifest](https://github.com/rohanparmar/engram/blob/c20eca0b0ded40c352d2e6261a201eee3f7dd50d/tests/swarm/gateway/evidence/authored-navigation-20260917.manifest.json) retain
observations, commands, original reports, summaries and the final child process
exit/output receipt. Private cut/presentation/journal files remain local.

This is added qualification of unchanged production behavior, not a fabricated
red/green runtime fix. No failed physical attempt occurred; the deliberately
altered-scene rejection is a separate negative check in each successful run.
Root fmt/lint/test, independent integration review, canonical policy/effect
verification, GPU/LIVE and G1 acceptance remain coordinator-owned and unclaimed.
