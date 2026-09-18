# SW-32 interactive concept extension — 2026-09-18

## Bounded objective

The user chose an interactive sandbox with scenario controls, and confirmed the
World Labs environment is not downloaded yet: prepare its import. The
[concept contract](../campaigns/swarm-demo/concept-demo.md) records the behavior.
This continues the isolated concept delivered in PR290/main ac42e38f, not the
original SW-32 authoritative cockpit or physical/LIVE acceptance campaign.

## Implementation and boundaries

A deterministic local scenario model owns selection, dependency order, worker
reservations, holds, detours, stepping and completion. Native browser controls
connect its snapshots to robot/part poses, selected CAD targets, assignments,
component counts and illustrative coordination messages. Default is paused.
The original guided sequence remains available. Scenario reset and mode switches
retain the imported environment and its alignment in the same renderer instance.

No backend, policy, machine contract, generated binding, canonical data, dependency
or World Labs asset changes. No model or robot dispatch occurs. The original CAD
and pinned Spark/Three.js dependencies are reused. Procedural code is original;
no reference project code/assets or weights are redistributed. Local world import
is prepared; successful alignment of the user's future asset is NOT_RUN.

Inspection and service motion are illustrative support activity. Completion counts
selected construction parts, not qualified inspection or physical outcomes.
Removing this extension returns the separate concept to guided playback; the
existing authoritative viewer is unchanged.

## Development validation

- Model work followed red/green behavior checks. Nine new tests cover dependency
  and exclusive reservations, worker holds, lane incidents, detour continuity
  metadata, scope/swap/reset, invalid time inputs and defensive snapshots.
- All 22 viewer tests pass after integration. Production TypeScript/Vite build
  passes; existing large Spark bundle warning remains.
- Headed Chrome on Apple M5 Max Metal verified actual rendered poses: blocked
  cargo holds while east work progresses; detour starts at the same part/robot
  position; offline assembler/inspector poses freeze; CAD toggle preserves the
  sandbox pose; selected scope hides other parts; all 28 final solids reach
  their CAD targets.
- UI interaction, import-reset regression, independent Standards/Spec review and
  frozen root gates are pending. No final pass is inferred from the focused checks.
