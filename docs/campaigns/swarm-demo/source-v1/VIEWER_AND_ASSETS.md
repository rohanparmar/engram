# Viewer, prepared world and visual acceptance

## 1. Reuse exactly the useful reference
Reference: isaac-mason/scifi-fetch-quest @ 187b94b209011b53b9a7fe8ea231b0a95f4a7956. The repository README declares MIT for code. Inspect attribution and every bundled asset's actual terms before distribution; do not assume code licensing automatically clears all model/world assets.

Read/reuse: `src/index.ts` renderer/Spark/SplatMesh setup; `src/scene.ts` centralized scene transforms/assets; `src/collider-load.ts`; `src/light-probes.ts`; `src/shadows.ts`; `src/performance.ts`; camera controls; `scripts/build-navmesh.ts`, `scripts/bake-probes.mjs`, `scripts/build-lod.sh` as needed. Keep a provenance map of copied files and adaptations.

Do not port quest state, character/NPC movement, cats, automatic finale, skipToStage, authored task-success transitions or controller-driven robot transforms. Its physics/character code is not an articulated-robot implementation. Remove it for mission bodies. An independent spectator controller may use its own collision queries but cannot move real simulation bodies or count as a worker.

Implement in `ui/swarm/` under Engram with its existing Node/pnpm lock. Keep Three.js WebGLRenderer and Spark stable; do not add a WebGPU rewrite for the launch. Port minimal source into Engram rather than requiring a second actively modified repository or a mutable remote submodule. Static data can be pinned in a local asset cache instead of committing huge binary files.

## 2. Prepared asset contract
The scene package includes a cached SPZ/RAD splat, render collider/occlusion geometry, conservative physics primitives or convex pieces, navigation input/output, light probes if available, robot work zones, charger/service/parts zones and explicit transforms. Each file has exact bytes/hash, source and license/provenance disposition. An inspector shows SOURCE: GENERATED / AUTHORED, not HOMEWALK_CAPTURED.

Use prebuilt LOD/probes first; do not make an optional rebake a boot requirement. The reference uses a hand-authored collider, and its collider script packs existing GLB triangles. It does not automatically infer dynamics from splats. MuJoCo ordinary mesh convexification can close a concave room, so never feed the whole interior as one convex mesh. Use primitive walls/floor and tested convex pieces, retaining open doors and routes.

At import: validate bounded assets, no path traversal/symlinks/unbounded downloads; establish source scale/orientation and approved workspace size; render collider overlay; run basis-vector/robot/CAD transform tests. A glTF extension, negative scale, hidden executable script, missing texture or unsupported splat version has a typed error. Scale changes affect physics, robot sizes and CAD consistently.

World generation is offline, optional and explicit. Accept a user-prepared Marble export or a permitted reference world. No World Labs API key, generation queue or network texture fetch is required while the mission runs. Runtime assets are same-origin immutable local files; range requests for RAD must work. 'Offline rehearsal' includes disabling external asset network, not just disconnecting a cloud generator.

## 3. Dynamic objects and occlusion
Robots, batteries, modules, construction parts and progress overlays are mesh assets separate from static splat. All dynamic object poses and joint states are from authoritative snapshots. Interpolate between compatible `(run, epoch, scene, sequence)` snapshots only. Render at a short fixed presentation lag; bounded extrapolation must freeze with a stale badge, never run a second physics prediction that becomes authoritative.

Out-of-order packets drop. Gaps request a new snapshot. A tab hidden/resumed or connection replaced cannot cause a giant dt step or old-epoch motion. A UI restart rereads mission state; it never reseeds task progress.

Use the reference's probe and shadow-catcher approach to ground new meshes in the world. Probes affect appearance only. Verify depth/occlusion by moving a robot behind a known wall and carrying a panel through a doorway. Ensure transparent splat sorting and mesh shadows do not produce visible-through-wall robots or holes. Avoid keeping the same static object in the splat while treating it as a removable dynamic asset; choose an empty pad or remove the static visual explicitly before freezing the scene.

## 4. UI hierarchy
Primary canvas occupies most of the screen. Top strip: accepted mission, verified components/total, current run mode, scene provenance and simulation speed. Side panel: each worker's role, current task, measured/estimated energy, health, service state and owner. Bottom strip: sparse real event timeline. Click a worker/assembly to open its path from proposed task through Decision, Execution, observations and verification.

Show both attempted work and verified work; a model message cannot fill a progress bar. Show goal revision visibly. Agent panel contains tool calls, short decision summaries and actual outputs, never invented chain-of-thought or typed theatrical chat. 'Thinking', 'waiting for tool', 'executing', 'denied' and 'unknown' are distinguishable.

Camera presets: whole site, cooperative lift, service bay, charge station, current incident and final CAD overlay. Automatic camera following is driven by actual events and can be disabled. No quest teleports or prerecorded event schedule. One continuous capture can include a supervisor replacement and show uninterrupted world state.

Operator controls: start/pause/resume, stop mission, inspect receipts, replace supervisor, request checkpoint, select a clearly labeled test fault and replay a recorded run. Test faults require operator credentials and produce audit events; agent role cannot call them. There is no 'complete stage', 'reset battery' or 'repair instantly' control in live UI.

## 5. Visual gate
Inspect on the actual launch Mac in a real GPU-backed browser. Headless Playwright contract tests alone do not establish splat appearance (the reference itself uses headed Chrome for probe baking). Capture screenshots/video for loading, assembly, occlusion, charging, exchange, repair, retirement, stale stream, restart and final comparison.

Target 1080p, DPR <= 1.5, p95 frame <= 33.3 ms on canonical seven-body scene. Tune LOD, resolution/probe counts and UI frequency before reducing physics quality. Record actual CPU/GPU/memory, renderer and browser versions. A prebuilt generated worksite is an asset dependency; it is not a promise that any arbitrary Marble output will be navigable or fast.
