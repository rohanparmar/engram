# Paste this into the Engram coding agent

You are implementing the complete Engram-only construction-swarm demonstration in this bundle. This is a direct bounded objective. Use the current Engram checkout and preserve all unrelated work. **Do not modify, run, import from or wait on Homewalk.** Do not make PR #251, LingBot, camera calibration, eleven-phone setup, World Labs API access or broad native-platform parity prerequisites.

Place this unchanged handoff under `docs/campaigns/swarm-demo/source-v1/` if it is not already in the repo. Read START_HERE.md, BUILD_PLAN.md, SOURCE_AUDIT.md, INTERFACES.md, SIMULATION_AND_SERVICE.md, VIEWER_AND_ASSETS.md, ASTRA_AND_CAD.md, TASKS.jsonl, ACCEPTANCE.jsonl and RUNBOOK.md. Read current AGENTS.md and the affected canonical contracts. Preserve the original handoff hashes. Record implementation deltas separately, never silently rewrite the source plan.

### Product
Live GPT-6 Astra supervises six active robot workers and one parked replacement in a prepared Gaussian-splat worksite. The robots construct four solar-module assemblies and two rack frames in actual MuJoCo dynamics. Engram commits task ownership, reservations, bounded commands, handoffs, memory and verified completion. Demonstrate charging, robot-assisted battery exchange, wear-dependent degradation, physical module service, post-repair testing, retirement/replacement, an unexpected blockage, fresh supervisor restart and durable backend recovery. Report all modeled abstractions. No fake success, teleported construction parts, timer-only repairs or fixture fallback in LIVE mode.

### Scope and reuse
Reuse Engram's Event/evidence, Decision/Execution/Outcome, Procedure/RobotManifest and persistent database foundations. Add a bounded mission owner and simulation profile rather than a second authoritative game-state store. The current starter actions are ownership-specific; do not bend them into generic mission execution or widen the fixture executable allowlist. New simulation dispatch is separately selected and registered.

Port only the useful source from `isaac-mason/scifi-fetch-quest` pinned in SOURCE_AUDIT.md. Retain copyright and attribution. Run its unchanged example once as an external-source smoke check, then port rendering, splat loading, probes, shadows and camera controls into Engram. Remove quest/NPC progress logic and debug skip-to-success tools. Robot/object transforms come only from the MuJoCo state stream. Crashcat must not control these bodies; Navcat may advise routes, not teleport workers.

### How to work
Start SW-00. Reconcile current main and in-progress changes, then establish contracts and owned paths. Use one coordinator with up to three isolated implementers: mission/ledger; physics/controllers; viewer/assets. Coordinator owns shared proto, manifests/lockfiles, launcher, live-agent integration and acceptance. With one agent, follow the graph topologically. Do not share a writable worktree or Cargo target across concurrent implementers. Do not mark canonical milestones DONE just because this campaign passes.

Close gate G1 early: a live model calls Engram, Engram authorizes one real robot action, MuJoCo executes it, Engram verifies the observation, and the browser reflects that result. Continue that same path to the complete mission. Add tests before hardening/refactoring a completed vertical slice; no broad rewrite or new platform framework.

### Required operational rules
No implicit model calls, paid generation, code/model downloads or credentials in prompts/logs. Use exact lockfiles; setup downloads require an explicit setup option. LIVE requires current API access, an operator-specified spend cap and model preflight. Missing credentials or assets are a typed blocker; build and test the independent slices meanwhile. Do not ask for a specification already supplied here. If a genuinely new protected decision is required, identify its exact scope while continuing unrelated work; never fabricate approval, source qualification or test outcomes.

Implement commands in RUNBOOK.md. Test actual installed binaries/SDK/processes and persistence, not only mocks. Run narrow tests and the repository's exact format/lint/test gates on a fixed clean implementation revision without concurrent edits. Preserve intentional hosted-CI settings; do not re-enable GitHub Actions. Record command lines, source pins, stdout/stderr artifacts, exit codes, skips and failed attempts. Require real GPU-browser visual inspection separately from headless contract tests.

### Completion
All required acceptance cases must PASS on a single frozen artifact/configuration tuple, with three consecutive LIVE canonical rehearsals and the held-out disruption cases specified in ACCEPTANCE.jsonl. Record a continuous launch run with live/recorded, scene provenance, physics speed, energy/wear model and agent/body counts visible. A deterministic test or replay can be delivered separately but cannot stand for live Astra.

Deliver the runnable Engram branch, setup/launch/replay/resume commands, cached scene/robot assets with valid distribution rights, CAD plan, operator runbook, full evidence manifest and explicit limitations. Leave Homewalk untouched. Do not say DONE until the full gate passes; report exact blockers and remaining task IDs instead.
