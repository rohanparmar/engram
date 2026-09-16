# SW-03 initial presentation and authored worksite

Status: **initial shell implemented; SW-03/full A27 not DONE**. Recorded native
physics poses rendered on the actual GPU. Authenticated mission-serving
integration, independent review and root implementation gates remain pending.
No LIVE call, model key, provider request, paid generation or external Homewalk
application was used. This work consumed no LIVE test budget.

## Implemented surface

The scoped `@engram/swarm-viewer` package uses the root Node 24.19.0 / pnpm
11.20.0 toolchain and coordinator-authored frozen lock. Exact dependencies are
Three.js 0.184.0, Spark 2.1.0, @types/three 0.184.1, TypeScript 5.9.3 and Vite
8.1.0. It uses the root's existing @bufbuild/protobuf 2.14.1 and generated
PresentationSnapshot schema. No root lint/toolchain replacement occurred.

The port retains Spark/SplatMesh, spectator orbit camera, DPR controls, packed
irradiance probes and a collider shadow receiver. All mission-body poses come
from complete same-origin SSE snapshots; no quest/controller/Crashcat or local
physics updates were ported. Event summaries are DOM text. Mode, simulation
tick/time, viewer elapsed time, cursor, body/robot/agent/call counts and energy/
wear multipliers remain distinct. Server role/session enforcement belongs to
the coordinator; this viewer does not provision or mint credentials.

Asset reads verify the exact canonical cached manifest hash, then each consumed
asset's length/hash before decoding. Source URLs are never fetched. The first
profile supports bounded non-paged RAD, GLB and v2 packed SH probes. Complete
snapshots eliminate delta buffers; regressing epoch/tick/cursor frames are
discarded, a new epoch replaces the frame and immutable run changes block.
Disconnected/stale data freezes. Unknown body names are checked before changing
any visible pose, so a failed frame cannot partially move the model.

## Original permitted world

`demo/swarm/assets/authored-worksite-v1/` is an original **AUTHORED** parametric
Gaussian worksite under Apache-2.0: 98,684 Gaussians, 30 × 22 m pad, 22 matching
static box colliders, eight marked zones, 4 m service doorway with 2.8 m clear
height, visible obstruction barrier and 500 Hz native recipe. It is not a
capture, trained reconstruction or generated photorealistic environment.
Analytic ambient SH probes are authored coefficients, not a baked-lighting
claim. Navigation is explicitly unqualified design metadata. Controller
qualification waypoints are distinct from painted work-zone IDs; the mission
owner must admit an explicit catalog.

- Scene hash: `9ea05ab8312c2a79331cda81829a39f7ca24b828c60160b47c0ed3c319476bc3`.
- Static MJCF SHA256: `5c3697408d63dc53265befcd29d462da5402b9db7966c1fe9b5c5137bebfdf3b`.
- Native composed model SHA256: `5e7fd0423c35a5eb4970b5a16b657b1cf63d93e3a79a38a5ffb154fac402ee98`.
- Native visual metadata SHA256: `8b24407b28343ae2f8dce94e4c86ddc7c1857b72442b7c8a9dcfc4e60cf365fd`.
- Robot GLB SHA256: `d0cea70a1d1dc9fcbe3c4f3adcfc2777c47401f275ef277eb28bdd17ebb8590d`.

The 42 robot geoms/21 body mappings derive from the physics lane's trusted
native export, not imagined capabilities. Boxes use native half extents,
spheres native radius and cylinders native radius/half length/intrinsic Z.
Curved primitives are triangulated for display. Their exact local poses and
model/profile/recipe hashes remain in GLB extras. No arm, cooperative lift or
construction completion is implied by these seven mobile bases.

The glTF document's explicit Y-up conversion is undone at format import; one
named manifest transform maps canonical Z-up to Three.js Y-up. Static meshes,
splats, robot body poses and labels share that group. The probe shader samples
through its inverse. The importer accepts all seven assets with downloads
disabled. This resolves rights for this original bundle; upstream sci-fi scene
rights remain UNKNOWN and its private source assets are not redistributed.

## Observed evidence, 2026-09-17

The [retained evidence](../../../demo/swarm/assets/viewer-evidence/manifest.json)
contains commands, logs, source hashes and original screenshots. The reference
port notices and retained MIT texts are in [NOTICE](../../../ui/swarm/NOTICE.md).

Actual Chrome 152.0.7977.84, WebGL2, `ANGLE Metal Renderer: Apple M5 Max`, on the
same macOS 26.5 host loaded all 98,684 splats and all 21 native body poses.
Desktop 1920 × 1080 and mobile 390 × 844 were inspected. Network interception
blocked external HTTP requests; the final resource list contains localhost
only. Probes/shadows toggled with GL error 0. The observed 100–120 fps UI samples
are not a performance qualification or benchmark.

The fixture source is a settled native frame at epoch 1 / tick 250, with exact
poses retained. Its canonical envelope, paused mode, fixed cursor and counts
are explicitly recorded test inputs. The journal says
`RECORDED_NATIVE_PHYSICS_FIXTURE`, with zero agents/model calls. This is not
authenticated owner output, live dynamics, a canonical Outcome or G1 proof.

Observed failures and corrections: initial scene load exposed self-recursive
shadow-receiver traversal; the same browser load assertion failed and then
passed after receivers were excluded. A depth bias removed coplanar collider/
splat interference. The first robot GLB used matrices and the importer refused
it; exporting explicit TRS corrected that without weakening import validation.
The initial copied lock was stale; frozen installation refused it, then passed
after the coordinator restored its intended update. Vite's unsupported `--root`
argument was corrected by building in the package directory. Browser offline
emulation did not interrupt the already-open SSE socket; the real owned server
was stopped/restarted instead. No failed attempt is counted as a pass.

The stopped server produced a stale badge with unchanged poses; restart resumed
the same frame. A higher-epoch transport fixture was accepted and reordered old
data discarded. An unregistered body blocked without changing the prior 21
poses. Corrupt RAD response bytes blocked on the hash check. All original native
pose bytes were restored after transport perturbations.

Final narrow checks: five presentation tests including the canonical uint64
golden; one offline authoring/import test; all 26 importer regressions;
TypeScript typecheck; Ruff check/format; Prettier check; production build; and
`git diff --check` passed. Vite reports a 5.68 MB JS chunk (about 1.97 MB gzip,
including Spark/WASM); this known size warning is retained. The dependency emits
the Three.Clock deprecation warning. Root `just fmt`, `just lint`, `just test`
and independent Standards/Spec review are coordinator integration work and are
not counted as passed here.

Local self-review used fixed base `727604e7` (the integrated sequence-25
contracts), SW-03 and INTERFACES. It found and corrected the partial-pose update
hazard before the unknown-body browser test. This is not an independent review.
The owned browser session was closed successfully and both recorded server
processes were stopped; the final port 5187 listener check was empty.

## Remaining acceptance

A02 has original permitted/offline component evidence; the real launcher/API
must still serve and authorize it. A03 has inspected collider/basis alignment
and the separately reported native composition check; CAD anchor, attached
battery and representative robot door sweeps remain broader qualification.
A27 still needs real owner state/restart binding, cooperative lift, swap/repair
and CAD overlays. Replay and actual LIVE/G1 remain NOT_RUN. No source file,
schema, marker, fixture or screenshot substitutes for those gates.

Primary format/source references opened during this work:
[pinned reference](https://github.com/isaac-mason/scifi-fetch-quest/tree/187b94b209011b53b9a7fe8ea231b0a95f4a7956),
[Spark v2.1.0 RAD decoder](https://github.com/sparkjsdev/spark/blob/v2.1.0/rust/spark-lib/src/rad.rs),
[Spark SplatMesh](https://sparkjs.dev/docs/splat-mesh/),
[glTF 2.0 specification](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html).
The RAD writer is an independent bounded uncompressed-v1 implementation of that
format; actual Spark decode/render proves this generated file loads.
