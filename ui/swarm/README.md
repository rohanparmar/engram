# Swarm presentation

Read-only Three.js/Spark viewer for the Engram simulation campaign. Open the
launcher-provided same-origin URL with `?mission=<UUIDv7>`. The first authenticated
SSE `snapshot` determines the immutable scene; no fallback world or mission state
is supplied by the browser.

`/v0/swarm/missions/{id}/stream` emits complete canonical
`engram.demo.v1.PresentationSnapshot` protobuf JSON. The generated schema decoder
and a bounded projection check version, scope, names, scalar limits, poses and
ordering. UUID bytes must match the mission URL. Cursor gaps are safe because
every event is a complete snapshot. Older epoch/tick/cursor frames are discarded;
a new epoch replaces the visible snapshot. Run, scene, scope or clock-rate changes
require a fresh presentation session. Stale or disconnected state freezes the
last body poses. Spectator camera damping is the only per-frame motion.

The scene is read from `/v0/swarm/assets/{sha256_hex}/scene-package.json`; the raw
manifest bytes must hash to that address. Every consumed asset is bounded and
hash-checked before Spark/glTF/probe decoding. These are same-origin reads with
redirects refused. Asset source URLs are informational and never fetched.
The importer and authenticated server remain responsible for authorization,
rights, content allowlists, static composition and native model hash binding.

This first profile requires one non-paged RAD file, `collider.glb`, v2 packed SH
probes and optional `robot-visuals.glb`. The exact native body name is preserved
in each glTF node's `extras.bodyName` because glTFLoader sanitizes node names.
The bundle records source MJCF/profile/recipe/metadata hashes. Standard glTF Y-up
is converted explicitly to scene Z-up; `view_from_scene` is then applied once.
Curved native primitives are triangulated for display (32 cylinder segments).
The absent-model fallback is labeled **pose markers only**, never robot geometry.

The construction package uses the same body-node GLB contract for 49 native
bodies. Its offline exporter adds bounded indexed CAD meshes from the compiled
native world, with no body placement in the asset. Existing snapshot delivery
sets every robot and workpiece pose; no additional viewer physics or mesh wire
schema is introduced. See `demo/swarm/assets/construction-worksite-v1/README.md`
for source hashes, geometry bounds and qualification limits.

With the repository managed toolchain:

```sh
./scripts/mise.sh exec -- pnpm --filter @engram/swarm-viewer build
./scripts/mise.sh exec -- pnpm --filter @engram/swarm-viewer test
```

The frozen root lock and Node/pnpm pins are owned by the coordinator. Development
`pnpm --filter @engram/swarm-viewer dev` serves the UI only; it supplies no mission
API, authentication or simulation. Use the trusted launcher for product operation.
`tests/swarm/viewer/serve_recorded_fixture.py` is a loopback-only visual test
harness with explicit recorded/native fixture labeling, never a LIVE service.

See [qualification](../../docs/campaigns/swarm-demo/viewer-qualification.md) and
[source notices](NOTICE.md). Complete A27 includes cooperative lifts, repair,
CAD overlay and authoritative reconnect evidence beyond this shell.
