# Proposed bounded persistent-memory campaign continuation

- **Status:** Accepted for bounded Engram mapping and sequencing, 2026-09-05
- **Authors:** Engram contributors
- **Created:** 2026-09-05
- **Discussion:** Local maintainer review; no PR opened by this continuation
- **Supersedes:** None
- **Superseded by:** None

## Summary

Continue the Engram-owned portion of the recovered campaign from reviewed
checkpoint `5a6ad1c13aa30cc39367006c5d66719e2ffc5211`. Preserve the working
E-01/E-02/E-04/E-06/E-07 foundations and their limited acceptance claims.
Approve the reconciliation (`docs/campaigns/persistent-memory/RECONCILIATION.md`)
as the bounded mapping, without marking any canonical task DONE or waiving
individual campaign acceptance. Homewalk remains on the other machine.

## Motivation

The initial implementation had only two of the original planning documents.
The complete recovered task records expose missing requirements, including
E-01 reset-agent, snapshot and distinct durable journals. The original source
audit covers `86278a18`, not the current implementation. The current candidate
slices do not prove the captured-home product acceptance matrix.

## Detailed design

The original campaign graph remains an immutable historical planning overlay,
not an execution ledger or input to Homewalk taskctl. The reconciliation maps
all 52 campaign tasks and their individual implementation/acceptance rows.
Canonical Engram milestone tasks retain their existing states and dependencies.
The maintainer's current instruction assigns Engram implementation, not access
to or acceptance of Homewalk, hardware, models or real site data.

Proposed next sequence after this mapping is approved:

1. Create the Engram-owned C-02 canonical contracts and Rust/Python compatibility
   fixtures. Reuse canonical Event wires and evidence selectors; record exact
   consumer digests. Obtain interface/version compatibility review before
   freezing the interface for public integration.
2. Prepare C-03 world and recovery profiles; obtain ontology, simulation
   recovery-envelope and quality-profile approval. Do not invent geometry,
   freshness or robot capability qualification evidence.
3. Close remaining E-01 persistence prerequisites and E-02 admission; then E-03
   staged reviewed imports, E-04 external mappings and E-05 source-bound
   validators, respecting their original dependencies.
4. Connect qualified inputs to preserved E-06/E-07; implement E-08 freshness
   compilation once the dependency acceptance is satisfied.
5. Continue dependency-ready E-09 through E-17 under their separate approval
   gates. Defer H-01 through H-24 and X-01 through X-08 acceptance to the other
   machine and joint runs. Do not use local fixtures to waive those gates.

This approval would permit bounded Engram implementation sequencing despite
the canonical graph's broader TODO milestones. It would not make unfinished
campaign dependencies accepted or permit widening an invariant. Serialize
overlapping edits; the current branch owns only recovery/reconciliation and
the checksum-bound formatter preservation change. No implementation delegation
or shared-path concurrent edits are requested.

## Compatibility

Accepted RFCs and current machine contracts retain precedence. This RFC changes
no EMP field, enum, generated binding, SQL schema or policy. C-02's additive
contract creation is work to perform, not a requirement for the user to supply
a finalized schema. Public EMP semantics/releases require their own review.

## Security, privacy, and safety

No physical dispatch, production admission/authority, consent/retention change,
model promotion, unrestricted transport or simulator activation is authorized.
Human/model actor separation, current scope, exact signed wires, evidence
qualification, deny dominance and append-only history remain mandatory.

## Validation and observability

Verify original byte counts/hashes against the preserved manifest and retain
new planning-validation outputs separately. Use requirement-level evidence
states; record exact fixed implementation revisions for tests. Run narrow
preservation checks, `just fmt`, `just lint`, `just test`, and the explicit
`just memory-demo-persistence-test`, retaining logs and skipped checks. Test
success is not a maintainer approval or cross-repository acceptance receipt.

## Migration

No runtime or database migration in C-01. Original source artifacts remain
unchanged; subsequent implementation receipts live outside `sources/`. Later
schema changes allocate the next migration at their actual implementation time.
Preserve historical data and prior deterministic artifact versions.

## Alternatives

Restarting the foundations discards tested work without meeting the missing
acceptance. Marking graph tasks complete from slices hides evidence gaps.
Treating the checklist as a finalized released schema reverses source precedence.
Retaining canonical task order is the default if this bounded mapping is not
approved.

## Unresolved questions

Does the maintainer approve this exact Engram-only mapping and bounded sequence?
C-02 compatibility and C-03 ontology/quality/simulation approvals remain separate
decisions, as detailed in the review package (`docs/campaigns/persistent-memory/CONTRACT_REVIEW.md`).
Homewalk must supply its own current-head, Swift marker and end-to-end receipts.

## Decision

Accepted by maintainer Rohan Parmar on 2026-09-05 in direct response to the
mapping/sequence approval request: "I give you all my approvals." The exact
approval record (`docs/campaigns/persistent-memory/APPROVALS.md`) scopes this to the
Engram-owned campaign and disclosed contract/profile design. No material
conflict was disclosed. Required implementation review and acceptance evidence
remain separate; original and canonical task statuses are not changed by this
decision. No approval is inferred from the recovered bundle, review agents or
test success.
