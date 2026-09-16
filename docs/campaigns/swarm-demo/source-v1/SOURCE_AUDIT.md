# Source audit and scope delta
Read-only audit performed 16 September 2026. No repository source was changed, no product test was independently executed, no upstream example was launched in this authoring environment and no paid API was invoked. The plan validator tests only this handoff.

## Frozen starting points
- Engram: `rohanparmar/engram` main `09b8c0c53069e9cc9315429ff124c9ba33a797ad`. Remote branch read still names merged #250. The existing Homewalk-focused clock work is not a dependency for this separately declared simulated source.
- Viewer: `isaac-mason/scifi-fetch-quest` main `187b94b209011b53b9a7fe8ea231b0a95f4a7956`. This is an external reference read, not permission to modify its upstream repo.
- Homewalk: not part of this implementation. Its prior spec/branch work remains untouched. No new audit claims about its completeness are made here.

## Primary inspected sources
| Source at the exact pin | What inspection establishes | Limitation |
|---|---|---|
| Engram `crates/engram-execution/src/lib.rs` | Existing canonical run statuses, conclusions, evidence/event traces and distinction between termination and effect verdict | Does not establish a live swarm |
| Engram `crates/engram-execution/src/process.rs` | Process v4 Start/Observe/Cancel, bounded requests/reports and lifecycle identifiers | Not an existing one-world concurrent MuJoCo host |
| Engram `services/inspector-api/src/actions.rs` | Existing decision/execution/outcome and transactional patterns | Current starter route imports ownership/procedure fixtures and fixed simulated policy/authority; do not represent it as a finished generic mission API |
| Engram `Cargo.toml` | Workspace crate/service layout and Rust lint policy | No `engram-mission` member at the inspected revision |
| Engram `package.json` | Node >=24.19.0 <25, managed pnpm 11.20.0, root Prettier/workspace behavior | Do not replace with upstream pnpm/Biome settings |
| Engram `justfile` lines 1-160 | Existing root bootstrap/fmt/lint/test/db tooling | New swarm recipes are proposed, not currently available |
| Viewer `README.md` | Three.js WebGL, Spark streaming RAD, Crashcat, Navcat, asset scripts and code's MIT declaration | No robot/CAD/mission/hardware acceptance |
| Viewer `src/index.ts` | Renderer/lighting/splat initialization plus game/NPC/quest wiring to remove for mission control | Existing playable scene is not model-controlled robot execution |
| Viewer `src/scene.ts` | Explicit splat/probe/nav assets and hand-authored collider; centralized scene parameters | Collider does not become measured site geometry by importing it |

Prior conversation also supplied `engram-skill` Procedure/RobotManifest, fixture-only ProcedureRuntime, and AGENTS content at the same Engram pin. Re-read those affected files locally before editing. The nonexistent guessed `scripts/memory-demo.py` returned 404 during this audit; this plan does not rely on that path. Neither filename-search absence nor outdated campaign statuses are treated as an exhaustive census of unmerged work.

## Exact blob identities returned by reads
- `crates/engram-execution/src/lib.rs`: `3892bd5dc360b243e4989a5c171592b90190c1ad`
- `crates/engram-execution/src/process.rs`: `ee75c4461ac831bd368b3c7037cb03d260fcfb86`
- `services/inspector-api/src/actions.rs`: `562c60016fade976ef69a25825323a3f2fb6ec0d`
- `Cargo.toml`: `258aad858e590051d0315278c0b6acc79e792130`
- `package.json`: `17d5b6576f4e1a5c4d032f85c3d5375f90113d41`
- `justfile`: `e4d3d0e567331de81f9a6fecb84f672a8f0b5066`
- Viewer `README.md`: `58a7d0d5bc716c9cdb714951d76c685422998ee1`
- Viewer `src/index.ts`: `95b484fc1e5192d29a6fc382137956092f21a819`
- Viewer `src/scene.ts`: `acdc3f555a51490526fdd4b779761aa201d852f3`
These are Git blob IDs, not SHA-256 file or build attestations. Pin source and record runtime hashes separately.

## Scope reconciliation with the earlier two-repository bundle
**Changed:** scene input is a prepared generated/authored asset; importer moves into the new Engram demo surface. Homewalk camera orchestration, eleven-phone input, source-clock validation, LingBot and metric reconstruction are deferred. The present user's explicit Engram-only instruction is the source of this bounded scope change.

**Retained:** real CAD/BOM, robots as worker agents, MuJoCo dynamics, evidence-bound memory/decisions, finite energy/inventory, dock and robot-assisted pack exchange, use-driven wear, module repair and postcheck, retirement/replacement, ownership/custody handoffs, independent completion, supervisor continuity, realistic presentation and measured scale boundaries.

**No silent promotion:** full native-platform, real-robot safety, empirical model/source qualification, all prior campaign tasks, user-site reconstruction and thousand-body physics remain separate obligations. Existing locked contracts are not loosened by this plan. The new SIMULATED profile must be explicitly selected and unable to address physical endpoints.

## External primary documentation
See SOURCES.json for exact URLs and consulted subject. The design decisions in this bundle are proposals by the author; official documentation only supports the underlying interfaces or reported upstream implementation. Prices, credits, hardware throughput and API access are not assumed. GPU-browser behavior, engine performance and the complete fleet loop still require execution.
