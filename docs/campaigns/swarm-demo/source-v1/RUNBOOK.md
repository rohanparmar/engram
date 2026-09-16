# Commands to implement and operator rehearsal

**Every `swarm-*` command below is a NEW target in Engram.** This document is an implementation contract, not evidence it already runs. Use existing `just doctor`, `just bootstrap`, `just fmt`, `just lint`, `just test`, explicit database migration policies and owned resources.

## Setup once
1. Reconcile source pins and ensure unrelated changes are preserved. Confirm macOS ARM64 or the chosen Linux profile with actual machine, OS, RAM, CPU/GPU/browser/disk and managed toolchain readings. Rohan's previously described Mac is context, not a performance guarantee.
2. Build pinned Python/CAD/MuJoCo and Node viewer dependencies in managed environments. Use explicit setup permission for dependency download. Do not invoke arbitrary remote scripts/model weights, download whole new simulators or change global toolchains at runtime.
3. Import a locally cached and permissioned scene, CAD and robot assets; verify hashes and prepare physics colliders/nav/probes offline. No Homewalk checkout or phone connection.
4. Configure private workspace, literal loopback origin, correct current local simulation-role grants and API key via trusted launcher. The key and capabilities never enter URLs, argv, prompts, commits or browser assets.
5. Supply a positive LIVE spend cap and max-run duration. Missing config fails early; no secret default budget. Test key/model with one explicitly authorized preflight call and record its actual usage.

## Proposed command surface
```sh
# New recipes to implement; paths are operator-supplied, never reconstructed from chat.
just swarm-doctor /ABS/PRIVATE/run-config.json
just swarm-setup /ABS/PRIVATE/run-config.json
just swarm-import /ABS/PRIVATE/scene-package.json /ABS/PRIVATE/run-config.json
just swarm-cad /ABS/PRIVATE/design-parameters.json /ABS/PRIVATE/run-config.json
just swarm-preflight /ABS/PRIVATE/run-config.json
just swarm-up /ABS/PRIVATE/run-config.json
just swarm-status /ABS/PRIVATE/run-config.json
just swarm-replace-supervisor /ABS/PRIVATE/run-config.json
just swarm-checkpoint /ABS/PRIVATE/run-config.json
just swarm-down /ABS/PRIVATE/run-config.json
just swarm-resume /ABS/PRIVATE/run-config.json
just swarm-replay /ABS/PRIVATE/exported-run/manifest.json
just swarm-report /ABS/PRIVATE/run-config.json
just swarm-test SW-13
just swarm-accept A22 /ABS/PRIVATE/run-config.json
```
Config fixes mode (`LIVE`, `DETERMINISTIC`, `REPLAY`), scene/design/controller/robot/profile pins, workspace, scope and explicit model/spend/time policy. Runtime must never change mode automatically. Setup can take an explicit `allow_dependency_download` flag in config; runtime requires all artifacts present. World generation is NOT a launcher function.

`swarm-up` supervises the persistent local Engram services, single MuJoCo host, agent runner and built same-origin browser frontend. It owns only processes it created, tracks boot identity and permissions, validates actual readiness, and prints one usable loopback URL plus run ID. No MinIO/NATS/Temporal redeployment solely for this bounded local application unless an actual reused owner needs it. Use the existing permitted local evidence backend and database mechanisms, with access checks intact. A documented minimal persistent profile is preferable to making every infrastructure placeholder a prerequisite.

Statuses distinguish STARTING, READY, MODEL_UNAVAILABLE, ASSET_MISSING, PHYSICS_UNAVAILABLE, BLOCKED and FAILED. Process exit is not 'mission completed'. Ordinary stop preserves all databases, state and original artifacts. Any destructive reset is separate, explicit, authenticated/confirmed and restricted to this validated workspace; never docker prune, global kill or delete unknown directories.

## Show flow
Load saved worksite/CAD. Display source type GENERATED/AUTHORED and SIMULATED robotics. Show accepted construction goal and workers. Start live mission. Follow actual part transport and cooperative installation. Show task ownership and real observed progress. Allow energy-driven handoff/dock/swap and wear-driven service; camera follows actual events. Show failed or changed condition, observed diagnosis and revised assignments. Replace supervisor with the visible operator control while world/DB persist. Show new provider session retrieving Engram state/experience, then continue to final verified CAD overlay. Retired worker's history and replacement identity remain visible.

Do not live-generate the world, rebuild light probes, recapture a site, tune physics, install packages or stitch different runs into a supposedly continuous live completion. A recorded successful run is clearly marked REPLAY. Manual operator input beyond accepted goal/start/test controls is recorded and disqualifies an autonomous-success claim if it supplies task solutions.

## Stop and recovery
API unreachable: viewer marks stale; local controls hold when authority expires. Restart owned service and reconcile. Model unavailable: show failure and pending jobs; no scripted fallback. Simulator fatal error: stop dispatch, retain evidence and load a coherent checkpoint only after verification; do not start a fresh world under old completed tasks. Budget exhausted: stop new model work, let valid controls end safely, retain incomplete mission. Unrecoverable assembly/maintenance: report safely blocked and preserve diagnosis.

## Readiness report
A generated report must list: implementation commit, clean status and changed-doc successor if any; asset and goal hashes; modes; exact model calls/usage; controllers and physics parameters; energy/wear abstractions; active/simulated/logical agents; all test cases with PASS/FAIL/NOT_RUN and source evidence; denied/unknown outcomes; replay/recording path; unresolved risks. Readiness is `READY` only after A01-A34 meet their conditions and three consecutive canonical LIVE completions. Scale claims have separate gates.
