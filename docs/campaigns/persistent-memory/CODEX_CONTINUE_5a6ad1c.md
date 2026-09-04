# Codex continuation handoff — Engram main 5a6ad1c

## Original files, not a replacement specification

The original `Engram_Homewalk_Demo_Build_Spec.zip` was recovered. All ten files listed in its manifest match their original byte counts and SHA-256 digests. Its two documents already committed under `docs/campaigns/persistent-memory/sources/` match the repository's Git blob identities at `5a6ad1c` exactly. The task graph and schema validation were rerun in a temporary copy and pass: 52 tasks, 20 dependency waves, no validation errors. This is planning-bundle validation, not a product test run.

The accompanying repository-layout ZIP supplies the complete original bundle under:

```
docs/campaigns/persistent-memory/sources/
```

It includes the requested `DEMO_TASKS.jsonl`, `INTERFACES.md`, and `SOURCE_AUDIT.md`, together with the original implementation spec, acceptance matrix, build order, schema, validator, manifest, README, and original validation report. This continuation note and its recovery receipt are separate files in the parent campaign directory. The ZIP does not replace the campaign README or task reports. Check for local changes before copying any existing source file; preserve divergent bytes for reconciliation rather than overwriting them.

The source bundle remains an immutable historical planning artifact. Its Engram baseline is `86278a18dcb6c4f1537eed77cb47c3c91670dc28`; its Homewalk baseline is `fceb11b0879f276d4a7094dfaada74a9c7df1810`. Do not change those original baselines or rewrite the original source audit to imply it covers the new implementation. Record new implementation/evidence status separately.

## Repository checkpoint checked

GitHub main was read at `5a6ad1c13aa30cc39367006c5d66719e2ffc5211`. The campaign README identifies implementation head `188b63c25c6ea894f9a50dc6b41b4087ee389cae` and the tip as a subsequent documentation checkpoint. This review read the campaign README, reports E-01/E-02/E-04/E-06/E-07, world-profile source, projection-engine public exports, persistence test source, source-directory listing, and Actions runs for the tip. It did not execute the repository, inspect the user's local worktree, or perform a comprehensive security/correctness audit.

| Campaign task | Checkpoint to preserve | Remaining acceptance boundary |
|---|---|---|
| E-01 | Persistent local Hub/Inspector profile and restart tests | Captured/live mode, agent-only reset and snapshot requirements, preservation of actual world/episode/procedure evidence as those paths become available. Inspect and reconcile every original task requirement. |
| E-02 | Exact source-policy pin shared across transports | Real Homewalk producer/schema/capability bindings and reviewed-source lifecycle. A pinned policy loader is not full Homewalk admission. |
| E-04 | Retry-safe canonical identity hypotheses | External candidate-to-entity mappings, staged import identity, source-bound review, and reconciliation. Semantic hypothesis retry is not outer request wire identity. |
| E-06 | Seven closed profiles and canonical projection persistence | Admitted source, exact evidence selector, clock/frame/anchor, review, and validator qualification. Structural synthetic support is not geometric verification. |
| E-07 | Internal exact-time reader and historical merged-parent remediation | Public scoped reads, source-age/identity presentation, evidence-open/lifecycle authorization, and compiler integration. |

The seven profiles in source are `owned_by`, `normal_location`, `observed_at`, `inside`, `on`, `in_room`, and `traversable`. Keep these meanings distinct. Do not rewrite or reimplement the working candidate slices merely because original task-file status is still `PROPOSED`.

E-03, E-05 and E-08 through E-17 remain outstanding in the campaign checkpoint. Existing fixtures or tables do not by themselves satisfy these tasks. Preserve canonical task statuses until their required acceptance succeeds.

## Continue from here

1. Add the recovered original sources under the campaign sources directory. Update the campaign README with a new recovery/reconciliation entry; preserve the earlier missing-file checkpoint as history rather than pretending the files were available during the initial implementation.
2. Reconcile C-01 against the actual current Engram head and the approved campaign scope. Produce a requirement-by-requirement delta identifying implemented, tested, partial, blocked and not-run work. Original `PROPOSED` task records are not an execution ledger. Keep the original task graph unchanged and do not submit it directly to `homewalk_taskctl.py`.
3. Read C-02 and C-03 before public integration work. `INTERFACES.md` is a proposed additive contract checklist, not a finalized OpenAPI schema or a released endpoint contract. C-02 explicitly assigns creation of the machine contracts and golden/negative fixtures. C-03 assigns ontology, capability, freshness and simulation-profile qualification. Reuse canonical types, preserve exact signed Event wires, record compatibility decisions and obtain the specifically required approvals. Do not assume delivery of this checklist itself grants an approval.
4. Once those dependencies are satisfied, prioritize closing the existing E-02 boundary and implementing E-03 staged reviewed import, the remaining E-04 mappings and E-05 validators. Connect these to the already implemented E-06/E-07 foundations, then E-08 freshness-aware compilation. This is the proposed next product path, not a claim that every dependency has already been accepted. Other dependency-ready work may proceed under the existing path locks.
5. Homewalk remains on a different machine. Implement and locally test Engram-owned contracts and conformance fixtures here; do not pretend to edit or exercise the unavailable Homewalk checkout. Record the exact contract and Engram revision that the Homewalk implementer must consume. Cross-repo acceptance remains pending until both sides run together.
6. Rerun `just fmt`, `just lint`, `just test`, and `just memory-demo-persistence-test` using the repository's managed toolchain on a clean, fixed implementation revision, without concurrent worktree changes. Formatting may change files; commit those changes and restart fixed-point verification if needed. Retain commands, outputs, checked revision and log digests. Reuse the existing separate PostgreSQL integration harness and record ignored/skipped cases honestly.

The checkpoint says the root `just test` pass began at `a3a4ffe` while E-07 remediation was developed. It explicitly does not claim immutable-final-head evidence. It separately records final-head projection-engine tests, the expanded PostgreSQL case, and seven persistence tests. Do not translate that into an independently rerun full-suite pass at `5a6ad1c`. The queried tip Actions list contained a successful Dependabot run, not a full application test workflow. This is an evidence gap to close, not proof that tests fail.

## References for the new checkpoint

- [Remote main](https://github.com/rohanparmar/engram/tree/5a6ad1c13aa30cc39367006c5d66719e2ffc5211)
- [Campaign checkpoint](https://github.com/rohanparmar/engram/blob/5a6ad1c13aa30cc39367006c5d66719e2ffc5211/docs/campaigns/persistent-memory/README.md)
- [E-01 report](https://github.com/rohanparmar/engram/blob/5a6ad1c13aa30cc39367006c5d66719e2ffc5211/docs/task-reports/E-01.md)
- [E-02 report](https://github.com/rohanparmar/engram/blob/5a6ad1c13aa30cc39367006c5d66719e2ffc5211/docs/task-reports/E-02.md)
- [E-04 report](https://github.com/rohanparmar/engram/blob/5a6ad1c13aa30cc39367006c5d66719e2ffc5211/docs/task-reports/E-04.md)
- [E-06 report](https://github.com/rohanparmar/engram/blob/5a6ad1c13aa30cc39367006c5d66719e2ffc5211/docs/task-reports/E-06.md)
- [E-07 report](https://github.com/rohanparmar/engram/blob/5a6ad1c13aa30cc39367006c5d66719e2ffc5211/docs/task-reports/E-07.md)
- [World-profile implementation](https://github.com/rohanparmar/engram/blob/5a6ad1c13aa30cc39367006c5d66719e2ffc5211/crates/engram-state/src/starter.rs)
- [Projection-engine exports](https://github.com/rohanparmar/engram/blob/5a6ad1c13aa30cc39367006c5d66719e2ffc5211/services/projection-engine/src/lib.rs)
- [Persistent profile tests](https://github.com/rohanparmar/engram/blob/5a6ad1c13aa30cc39367006c5d66719e2ffc5211/tests/persistent_demo.py)

No remote repository was modified by this handoff. No hardware, live model, simulator or benchmark run was performed.
