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

The requested companion film is rendered: 24 seconds, 1080p, original concept
footage and music. Read the [film report](../../task-reports/SW-32-concept-film-20260918.md)
for the local MP4, portable editable source archive, hashes, and verification.
Its project is `/Users/rohanparmar/Desktop/videos/engram-swarm`; the local Studio
uses port3017. Refresh server and Git state when resuming.

## Present or continue

1. The production preview uses `http://127.0.0.1:5187/concept.html` and the
   interactive build at `/Users/rohanparmar/Desktop/eg-concept-sandbox/.cache/swarm-concept-dist`.
   Development uses port5188. Revalidate listeners on a later run.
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
5. Read the [sandbox report](../../task-reports/SW-32-concept-sandbox-20260918.md)
   for frozen validation and known repository baseline failures. Preserve failed
   receipts and distinguish concept interaction from full Engram acceptance.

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
