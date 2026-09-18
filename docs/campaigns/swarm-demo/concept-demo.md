# Interactive solar workcell concept

## Bounded objective

On 2026-09-18 the user explicitly requested a presentation simulation before the
underlying full buildout is finished: a CAD computer operated through Codex,
recognizable robots performing tasks, and a visual of Codex managing assignments
and handoffs. The environment will be a downloaded World Labs Marble world.
The supplied reference is [scifi-fetch-quest](https://github.com/isaac-mason/scifi-fetch-quest)
and its [video](https://youtu.be/TiLRhSdGsqY).

The user then selected an **interactive sandbox with scenario controls**, and
confirmed that the world has not been downloaded: prepare its import now.
This authorizes an isolated concept simulation. It does **not** replace or
complete SW-32's authoritative event-driven cockpit, A27/A28/A29, any canonical
milestone, or the physical/LIVE acceptance campaign. The source plan and existing
`index.html` viewer are unchanged. No locked decision or policy is modified.

## Presentation contract

- `/concept.html` persistently identifies itself as SCRIPTED CONCEPT.
- The default is a paused interactive sandbox. Choose full workcell (28 parts),
  solar arrays (16) or equipment racks (12); optionally swap C1/C2 assignments.
  Apply & reset starts the selected plan afresh while retaining the loaded world.
- Open workcell, blocked west lane and C1 offline presets establish initial state.
  During a run, block/clear the west lane, choose a detour, take any of six workers
  offline/restore it, or step to the next completion/hold. Other eligible work
  continues; a reserved task pauses when an assigned worker becomes unavailable.
  Joint panel placement reserves both manipulators and waits for structure work.
- Sandbox counters and poses follow scenario state. A detour starts at the held
  delivery pose. Route clearing changes future work; an active detour keeps its
  current path to avoid teleporting. Inspection/service motion pauses when offline.
  Completion counts selected construction parts; inspection is illustrative and
  is not an independent acceptance gate. Scenario progress is not seekable.
- Guided demo preserves the 165-second authored sequence: design, parallel construction, cooperative
  handoff, an obstructed delivery lane and detour, inspection and completion.
- The design chapter shows a simulated Codex CAD workspace, feature tree, active
  operations and export progress alongside the actual original CAD geometry.
- The original design-v1 GLB supplies all 28 components: four solar arrays and
  two equipment racks. Six worker roles have distinct modeled geometry/colors;
  C3 is a stationary spare. Motion, energy, outcomes and activity are illustrative.
- Play/pause, reset, speed, camera presets and CAD targets are available in both
  modes. Guided mode adds replay, seeking and chapter navigation. Its seeking
  reconstructs state rather than retaining history. Modes preserve their own state.
- Users can import a local SPZ, standalone RAD, PLY or SPLAT environment and an
  optional self-contained GLB visual collider. Scale, offset, height, yaw and
  axis controls align both. No World Labs world is bundled. Imports are not persisted.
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
its code, the existing CAD asset, and licensed presentation assets. The existing viewer build is separate.
Open `/concept.html` for the paused sandbox. Apply a scenario, then choose Run
scenario or Next task. For repeatable guided inspection use
`?mode=presentation&t=85&autoplay=0`. Switch to Guided demo to show the design
sequence, then return to the sandbox for audience intervention. Import and align
the desired world when available; the user has not downloaded it yet.
Choose a relatively open work area with room for the roughly 26-by-26 scene-unit
workcell. Imported geometry does not automatically reposition the authored route.
SPZ/RAD exports retain their source axes unless the operator selects the flip.
Chunked RAD exports with companion files require a different loading route.

## Compatibility, safety and provenance

This uses the already-pinned Three.js 0.184.0 and Spark 2.1.0 dependencies and
existing Apache-2.0 project CAD asset. The visual rebuild adds pinned BSD-3-Clause
UR5e/Go2 geometry and CC0 Poly Haven surface, barrier and lighting assets, with
[licenses and provenance](../../../ui/swarm/public/assets/concept/PROVENANCE.md).
Carrier chassis, lifting pedestals, the industrial yard and choreography are
original illustrative work. No new dependency, model weight, generated wire,
protocol, schema or policy is added. This is authored kinematics, not physics.

The `film.html` entry offers deterministic 36-second scene/camera seeking for
full-frame captures through `window.engramFilm.seek(seconds)`. Capture uses
`tools/swarm/visual/capture-film.mjs`; the raw capture query omits its badge only
for compositing, where the final film retains a persistent concept disclosure.
The [visual rebuild report](../../task-reports/SW-32-concept-visual-rebuild-20260918.md)
records its checks, asset identities and replacement film.

The reference informs the rendering approach; no source or assets from that
project are copied into this deliverable. Its already-cached RAD/collider can be
used for private import QA; that does not establish redistribution rights.

Browser-selected files remain in memory locally. GLB headers, complete chunk
structure and resource references are validated before parsing; a local-only
loading manager also refuses external URLs. Failed replacement preserves the
current environment. Successful replacement discards the old collider so it
cannot occlude a different world. Removal of this separate page and concept
scripts is the rollback; canonical behavior is unaffected.

See [the sandbox report](../../task-reports/SW-32-concept-sandbox-20260918.md)
for the interactive extension. See [the original task report](../../task-reports/SW-32-concept-demo-20260918.md) for
observed checks, review and outstanding qualifications.
