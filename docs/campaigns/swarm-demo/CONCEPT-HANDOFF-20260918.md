# Resume the scripted concept presentation

## Current objective

The user explicitly shifted the immediate demo to a scripted illustration of the
intended product: Codex operating CAD, recognizable robots working, visible
coordination and handoffs, inside a World Labs world that the user downloads.
Read [the concept contract](concept-demo.md) and
[observed verification](../../task-reports/SW-32-concept-demo-20260918.md).

The implementation is `9fbb9e93b254da2211b713dc4b0d5284e95899c4` on
`task/SW-32-concept-demo`, pushed. `task/SW-32-concept-delivery` adds only this
handoff and retained evidence. Resolve the eventual PR/main merge live rather than
assuming the implementation SHA is main. Main before delivery is `a8eddc44` / PR289.

## Present or continue

1. The production preview currently runs at
   `http://127.0.0.1:5187/concept.html` from
   `/Users/rohanparmar/Desktop/eg-concept-demo/.cache/swarm-concept-dist`.
   The development preview uses port5186. Revalidate listeners if resuming later.
2. The user has not provided their World Labs export path. Import their standalone
   SPZ/RAD/PLY/SPLAT, optionally its self-contained GLB, then align scale/height/yaw
   and X/Z. Use the axis flip only if appropriate to that export. Imports live in
   browser memory and need reselection after reload. A new world clears its old
   collider. Preserve SCRIPTED CONCEPT labeling.
3. Show the design phase, transport/assembly, joint lift, blocked-lane detour and
   final CAD overlay comparison. Playback is 165s at 1× with pause/replay/seek.
4. Check actual geometry placement and occlusion in the supplied world. The reference
   RAD loader passed; that does not qualify the user's missing asset. Scripted paths
   need an open workcell area; they do not automatically avoid imported obstacles.
5. The frozen final root test has finished: exit 1 in 215.684162s. Its Python
   group reports 249 passes/1 failure on the existing `gen/manifest.sha256` digest
   mismatch, independently reproduced on clean main a8eddc44. Later fail-fast
   checks did not run. Fmt/lint and focused concept checks passed. The terminal
   receipt is retained in the task report and at
   `/Users/rohanparmar/.local/share/engram/swarm/resume-20260917/validation/concept-9fbb9-test.json`.

Success for the presentation is a coherent visible concept using the user's
aligned world. Full Engram acceptance is a separate unfinished objective.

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
