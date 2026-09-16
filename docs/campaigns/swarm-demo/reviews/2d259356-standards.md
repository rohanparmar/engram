# Standards review — gateway at 2d259356

Read-only, 2026-09-17. Reviewed these two distinct ranges, excluding intervening shared contracts/CAD:

- `git diff 3517d69ec09f27f6a113ba411a14436e02db0396...e3a8be309e5df8dfa66c002d4904f2f5db531d64`; sole commit `e3a8be3`, “feat(swarm): add single-world authenticated native gateway and durable effect cuts”.
- `git diff 5260a3c9cfc8415d75c2873a3f436acf5f9989c5...2d2593567542048fce658002834d414f3eb5711a`; sole commit `2d259356`, “Preserve native report production clocks and boot lineage”. Clean HEAD confirmed; both direct parents and DCO sign-offs verified.

Standards: AGENTS delivery contract; CONTRIBUTING branch discipline, tests/documentation and compatibility/security/provenance rules; PR template; issue routing; exact source SW-09, INTERFACES §§4/6–9 and SIMULATION_AND_SERVICE §§2/6; gateway contract/qualification.

**Documented-standard finding — P3:** `docs/campaigns/swarm-demo/gateway-qualification.md:58–60` says “Its command, Decision … must match immutable Initialize input.” `GatewayInitialize` contains no Decision reference; `gateway_state.py:479` checks configured scope/binding/authority/resources, while `contracts.py:168` checks the Decision ID's UUID shape. CONTRIBUTING requires accurate operational and safety evidence. Reword this sentence to distinguish configuration matching from the trusted operator's responsibility to supply an already committed Decision/command. Lines 5 and 69 correctly declare canonical admission pending; this is documentation precision, not an observed authorization bypass.

No material runtime Standards defect found. The reviewed code separates roles, authenticates peer/session/boot/sequence, bounds frames/queues/artifacts, journals acceptance before control, preserves original execution histories, measures stopping, and requires a durable native cut before terminal publication. Restart and missing-cut paths retain history and expose UNKNOWN. Production UTC/monotonic clocks and producer boot remain distinct from simulation time. No dependencies, generated bindings or process.v4 behavior change in these ranges.

**Evidence:** parsed all 35 receipts; all 11 initial and five follow-up source hashes match their respective commits. Retained results: latest 17 gateway tests PASS (22.494 s); 15 native regressions PASS (5.369 s); scoped Ruff/format/diff PASS. Real subprocess and storage faults are distinguished from injected fsync and offline export tests. I ran no tests/builds. Root gates, canonical admission, dynamic authority advancement, full restore, Linux/wrong-UID, power-loss and G1/LIVE qualification remain explicit gaps.

**Heuristic smells:** no material baseline smell warranting a change. One low-priority documentation finding; no runtime blocker established.
