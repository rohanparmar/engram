# Resume the interactive concept sandbox

## Current objective

The user explicitly shifted the immediate demo to a scripted illustration of the
intended product: Codex operating CAD, recognizable robots working, visible
coordination and handoffs, inside a World Labs world that the user downloads.
Read [the concept contract](concept-demo.md) and
[observed verification](../../task-reports/SW-32-concept-demo-20260918.md).

The guided concept was merged in PR290 at main `ac42e38f`. The interactive
extension is frozen at `3af93b5d551cc907336ac6110e7dd4976ed0131f` on pushed
`task/SW-32-concept-sandbox`; `task/SW-32-sandbox-delivery` adds only evidence and
handoff updates. That delivery merged in PR291 at main `26d73380`.

The user rejected the first film's appearance. The replacement visual source is
`fabe4aaa3c0a5c8d5b061a9e3a0dda334b70921c` on pushed
`task/SW-32-visual-rebuild`, with licensed articulated robots, daylight yard,
repaired load handoffs and reviewed courier routes. Read the
[visual rebuild report](../../task-reports/SW-32-concept-visual-rebuild-20260918.md)
for final film/merge provenance, evidence and the current root-check failure.
The separate 36-second project is
`/Users/rohanparmar/Desktop/videos/engram-swarm-v2`; Studio uses port3018.
The original project, 24-second film and source archive are preserved. The new
lean source archive requires footage regeneration and licensed music download;
it is not a self-contained media bundle. Refresh server and Git state on resume.

## Present or continue

1. The rebuilt production preview uses `http://127.0.0.1:5192/concept.html` and
   `/Users/rohanparmar/Desktop/eg-visual-rebuild/.cache/swarm-concept-dist`.
   Development uses port5191. The film is served on port5193 at
   `/renders/engram-swarm-v2.mp4`. Revalidate listeners on a later run.
2. The default sandbox is paused. Choose scope/preset/courier assignments, Apply &
   reset, then Run scenario or Next task. Block a lane, choose a detour or take a
   worker offline to show the affected work holding while eligible work continues.
   The full plan has 28 parts; solar has16 and racks12. Guided demo preserves
   design/CAD/transport/joint-lift/detour choreography and chapter seeking.
3. The user explicitly confirmed the World Labs environment has **not** been
   downloaded and asked to **prepare world import**. Import is ready. Continue
   with the layout preview until the user supplies their export; missing scene
   alignment is not a blocker for this requested preparation. Once supplied,
   select the local splat and optional self-contained GLB through Import world,
   align scale/height/yaw/X/Z and flip only when appropriate. Reset and mode
   changes preserve the loaded scene; reloading the page requires reselection.
4. Keep SCRIPTED CONCEPT disclosure. World geometry provides visual depth/shadow
   reference, not collision planning, navmesh navigation or physical acceptance.
   Inspect the actual user's geometry and choose an open workcell when available.
5. Read the visual rebuild report for current validation: 22 viewer tests and
   sampled geometry checks pass; root lint/test stop on the old film ZIP's size
   limit. Preserve failed receipts and distinguish concept interaction from full
   Engram acceptance. Review the complete encoded cut after animation edits;
   technical media checks alone previously missed visible route collisions.

The requested sandbox and importer preparation are the current deliverable.
A user-world qualification and the underlying full build remain separate work.

## Preserved engineering work

The pre-pivot engineering details remain in [RESUME-20260918](RESUME-20260918.md).
Reconcile current branch state before picking up those lanes. At this capture:

- `eg-canonical-resting-checkpoint`, `task/SW-30-canonical-resting`, clean
  `bd904552ff6094bdfa5e6d6bab63f3c13fe6d614`: reviewed canonical/resting/carrier
  fixes and evidence assembled; combined main delivery and full gates pending.
- `eg-resting-native`, `task/SW30-resting-native-owner`, clean
  `e75290add2fc5dbb197a8b23a0df44cabedb8c78`: native resting restart evidence;
  moving final-stop qualification remains separate/incomplete.
- `eg-mast-v20-evidence`, `task/SW-16-mast-approach-v20-proof`, clean
  `fa5afc55fb5963032fa8a23b3a1bd1e28e978dc2`: retained component/negative evidence;
  the latest carrier-empty evidence standards review is pending.
- `eg-worker-telemetry-wire`, `task/SW-32-worker-telemetry`, pushed WIP
  `390fcb021bac51f416e4da908966bb338a0211dd`: unfinished native
  worker presentation wire/code. Known Rust private MissionSnapshot import and
  C1 installed-SOC test expectation remain to fix. Generated output came from
  canonical sources. No final integrated pass or acceptance.
- `eg-six-worker-hud`, `task/SW-32-six-worker-hud`, pushed WIP
  `c26d1a3e455511bef8ee938e99276b6ffda1ba33`: unfinished authoritative
  six-worker HUD work, separate from this concept. Wire integration and final
  review remain. Preserve the local node_modules link as local setup, not source.

Keep paused physical Worlds, negative evidence and original traces intact.
A concept merge provides no approval for a different LIVE candidate, policy
activation or physical dispatch, and consumes no model/LIVE budget.
