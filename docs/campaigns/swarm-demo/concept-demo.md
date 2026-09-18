# Scripted solar workcell concept

## Bounded objective

On 2026-09-18 the user explicitly requested a presentation simulation before the
underlying full buildout is finished: a CAD computer operated through Codex,
recognizable robots performing tasks, and a visual of Codex managing assignments
and handoffs. The environment will be a downloaded World Labs Marble world.
The supplied reference is [scifi-fetch-quest](https://github.com/isaac-mason/scifi-fetch-quest)
and its [video](https://youtu.be/TiLRhSdGsqY).

This authorizes an isolated scripted presentation. It does **not** replace or
complete SW-32's authoritative event-driven cockpit, A27/A28/A29, any canonical
milestone, or the physical/LIVE acceptance campaign. The source plan and existing
`index.html` viewer are unchanged. No locked decision or policy is modified.

## Presentation contract

- `/concept.html` persistently identifies itself as SCRIPTED CONCEPT.
- A 165-second authored sequence shows design, parallel construction, cooperative
  handoff, an obstructed delivery lane and detour, inspection and completion.
- The design chapter shows a simulated Codex CAD workspace, feature tree, active
  operations and export progress alongside the actual original CAD geometry.
- The original design-v1 GLB supplies all 28 components: four solar arrays and
  two equipment racks. Six worker roles have distinct modeled geometry/colors;
  C3 is a stationary spare. Motion, energy, outcomes and activity are illustrative.
- Play, pause, replay, seeking, chapter navigation, speed, camera presets and CAD
  targets are available. Seeking reconstructs state rather than retaining history.
- Users can import a local SPZ, standalone RAD, PLY or SPLAT environment and an
  optional self-contained GLB visual collider. Scale, offset, height, yaw and
  axis controls align both. No world is bundled. Imports are not persisted.
- Collider geometry supports depth occlusion and shadow reception only. Authored
  paths do not use collision avoidance or navmesh queries. Crashcat/Navcat,
  baked light probes and actual Codex/CAD computer control are not implemented
  in this concept. These are not required to illustrate the requested workflow.
- No backend sessions, robot dispatch, canonical writes or model requests occur.

## Run and export

From the repository root with the pinned toolchain installed:

```sh
./scripts/mise.sh exec -- pnpm --dir ui/swarm run concept:dev
# Open http://127.0.0.1:5186/concept.html
./scripts/mise.sh exec -- pnpm --dir ui/swarm run concept:build
```

The production output is `.cache/swarm-concept-dist/`; it contains the concept page,
its code, and the existing CAD asset. The existing viewer build is separate.
For repeatable inspection use `?t=85&autoplay=0`. For a live presentation, start
at zero, import and align the desired world, close settings, then press play.
Choose a relatively open work area with room for the roughly 22-by-16 scene-unit
workcell. Imported geometry does not automatically reposition the authored route.
SPZ/RAD exports retain their source axes unless the operator selects the flip.
Chunked RAD exports with companion files require a different loading route.

## Compatibility, safety and provenance

This uses the already-pinned Three.js 0.184.0 and Spark 2.1.0 dependencies and
existing Apache-2.0 project CAD asset. Robot meshes and choreography are authored
procedurally in this change. No new dependency, third-party robot mesh, world
asset, model weight, generated wire file, protocol, schema or policy is added.

The reference informs the rendering approach; no source or assets from that
project are copied into this deliverable. Its already-cached RAD/collider can be
used for private import QA; that does not establish redistribution rights.

Browser-selected files remain in memory locally. GLB headers, complete chunk
structure and resource references are validated before parsing; a local-only
loading manager also refuses external URLs. Failed replacement preserves the
current environment. Successful replacement discards the old collider so it
cannot occlude a different world. Removal of this separate page and concept
scripts is the rollback; canonical behavior is unaffected.

See [the task report](../../task-reports/SW-32-concept-demo-20260918.md) for
observed checks, review and outstanding qualifications.
