# M5-009 / C02 observation lineage RFC draft

Status: Draft/Pending; documentation prerequisite only. Base
`52cd5e47d1199133f56444306c6323c9a3984121`, branch
`task/M5-009-observation-lineage-rfc-20260910`. The assigned bounded objective
is a new integrated decision artifact, not implementation of TODO M5-009,
M4-007, M5-002 or M5-010. No dependency or acceptance status changes.

## Change and contract

Add [the proposed RFC](../rfcs/proposed-observation-lineage-and-uncertainty.md)
using the repository template/process; append the engineering ledger. All
previous RFCs, canonical glossary, code, proto/schema/config and generated files
remain unchanged. The RFC recommends distinct receiver-owned original lineage,
derivation and correlation records, an exact proposed digest referent, explicit
versioned unknown uncertainty, total graph work limits and concurrent cycle
control. Schema/encoding/RLS/transaction/compatibility review must precede any
canonical write. Current starter independent count stays zero; absent Beliefs
stay absent, candidate explanations do not grant qualification or Authority.

Compatibility and safety are proposed, not activated: no v1 reinterpretation,
no fabricated zero uncertainty/root bytes, no graph-based permission, no read
repair, no consent/retention relaxation, no public/native activation. Migration,
rollback, alternatives, acceptance tests and human decision questions are
explicit. Maintainers assign the RFC number/reviewers and record any acceptance;
merging a Draft is not acceptance or protocol release.

## Provenance and review history

Adapted from the locally authored external proposal revision01 at
`/tmp/engram-e07-public-observation-design-20260910/PROPOSAL.md`, SHA256
`2427e2dee3e5850f39c3a0cfeb60c9cedf943cf7785e145a62fb0c17ebd25ef7`.
Original SHA256 `e003f619d4d67fd58cd0baf4a850ec6c11fd6794aa4aa6427af62f6a696d3314`
is preserved externally with the original source receipt and reviews. The
original Spec review found zero actionable findings; original Standards review
recommended bounded total traversal and freezing schema before writes, both
incorporated by revision01. Those reviews are not acceptance or review of this
new repository adaptation. No external model weights/media/vendor source are
added; no new authorship or license claim is made for supplied native plans.

The source trace and source identities preserve the original cf01 research
provenance. All17 recorded repository source hashes match this52cd base. Exact
input hashes and delivery receipts reside externally in
`/tmp/engram-e07-public-observation-design-20260910/rfc-delivery/`. The new RFC
links the normative local owners; original trace search scope remains limited
to the recorded contracts/planning bundle and does not claim a fresh complete
upstream implementation reread.

## Checks and limitations

Observed PASS: `python3 scripts/check_docs_links.py` on the new RFC, this report
and engineering ledger; `git diff --check 52cd5e4` on tracked changes and
`git diff --no-index --check /dev/null <path>` on each new Markdown file.
New-file no-index checks exit1 with empty diagnostics because file contents
differ from /dev/null; tracked whitespace and link checks exit0. Initial checker
wrapper wrongly required exit0 for no-index, then corrected only its expected
status; no document whitespace correction was needed. Exact commands, exit
codes and log hashes are retained in external checks.json.
No new tests or implementation were added. `just fmt`, `just lint`, `just test`,
Cargo, PostgreSQL, device/hardware and acceptance scenarios are NOT RUN for this
assigned docs-only scope; root owns the separate identity runtime. Proposed
acceptance cases remain NOT RUN. Independent review, maintainer decision, signed
commit/PR delivery and any subsequent implementation remain pending.

## Independent review of the repository Draft

Both review axes completed against the original three-path source freeze with
zero demonstrated defects. Earlier pending-review wording records preparation
status. These reviews cover the Draft discussion artifact only; they do not
accept the proposed semantics, resolve open decisions, approve implementation
or establish runtime/qualification evidence. The exact review texts follow.

Source `STANDARDS_REVIEW.md`, SHA256 `9ffed537052a851fabb64e007492ca2e45f3b0b4a645d3f692fd09363ff2461c`.

```text
# Standards review — proposed observation lineage RFC

No material Standards finding in the three frozen documentation paths against52cd5e47d1199133f56444306c6323c9a3984121. Verified all declared lengths/hashes and exact append-only ledger prefix. This reviews the repository adaptation, not merely its earlier external draft.

The new RFC supplies every substantive template section: summary, motivation, detailed design, compatibility, security/privacy/safety, validation/observability, migration, alternatives, unresolved questions and Decision. Draft/Pending and unassigned number/discussion are explicit; the maintainer-only Decision remains uncompleted. No existing RFC, canonical glossary, protocol field, generated type, policy or dependency status is amended.

Source references preserve M5-009 ownership/dependencies, current zero independence, unknown uncertainty and distinct original versus correlation identity. Schema/encoding/RLS/transaction freeze precedes canonical writes. Total nodes/edges/depth/bytes/time accounting, cancellation and concurrent-cycle refusal remain inside the owner; partial traversal cannot become an independence result. These retain both prior Standards recommendations. Digest domain/fields and v2 negotiation are proposed, with unsupported representation refusal rather than silent v1 coercion.

Rollback retains immutable lineage and old readers; raw evidence/current consent and MemoryRead ownership remain required. No graph record, cached digest, SOURCE review, or draft merge becomes Authority or physical/native qualification. Proposed tests and separate implementation gates remain unrun. No speculative graph/plugin framework or actionable documentation smell was introduced.

Task report accurately distinguishes external prior reviews from this new adaptation, preserves local source provenance, and discloses focused checks versus skipped full/runtime gates. Recorded no-index exit1 is explained as content difference with no whitespace diagnostics, not disguised product success. DCO commit and formal discussion link remain delivery steps; merging this Draft is not acceptance. No runtime, source edits or approval changes by reviewer.
```

Source `SPEC_REVIEW.md`, SHA256 `826c4f5e299b7f6166fdbee1602edce45591320e3e2d837165f9937bfe3365e7`.

```text
# Spec review of the repository RFC draft

No demonstrated Spec defect in this three-file, explicitly unaccepted proposal. Root read the full new RFC and task report, checked the frozen source hashes, and checked the canonical evidence-independence example and metrics, FR-VAL-002, exact M5-009 task/dependencies, C02 observation fields and Rust/Python validators, signed optional clock uncertainty, and governance decision process directly.

Original acquisition identity, exact retained dependency coordinates, derivation reachability and empirical correlation remain distinct. The proposed digest names an immutable receiver-authored statement, not an independent-evidence count, qualification or capability. Existing starter zero counts and M5-009 TODO/dependencies remain unchanged; second-source/HUMAN/Outcome and calibrated counts remain explicit unsatisfied acceptance obligations. The four proposed records do not claim existing canonical storage or alter glossary semantics.

The proposal preserves v1 validation and names a versioned alternative for unknown uncertainty, rather than inventing zero or a root digest. Missing Beliefs remain missing. Current source/consent authorization, complete buffered output, no read repair, non-disclosing hidden-parent refusal and whole-operation work limits are retained. Schema/encoding/uniqueness/concurrent-cycle/transaction rules must be frozen before canonical writes, with additive migration and retained-history rollback. No code or protocol activation implements these proposed rules.

The future acceptance table is NOT_RUN; drafting does not establish hardware, empirical correlation, public compatibility or release approval. Final schema field numbers, capture proof profiles, correlation policy and version negotiation are still decisions to resolve before acceptance/implementation. This review approves the document as a Draft discussion artifact only, not those outstanding decisions or M5 completion. Documentation checks are accurately scoped and full runtime gates explicitly skipped. Existing RFCs/glossary/machine contracts are unchanged.

Root performed no runtime for this review. Native architecture and locked policy/protocol decisions still require their own recorded human approvals under GOVERNANCE.md.
```
