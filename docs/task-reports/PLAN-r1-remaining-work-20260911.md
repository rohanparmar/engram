# PLAN — R1 remaining-work estimate, 11 September 2026

Added a new [dated R1 estimate](../planning/2026-09-10-integrated-product/R1_REMAINING_WORK_ESTIMATE_2026-09-11.md) on delivered main `5636cf48ba2d30bfd0ac65b2c6a0a4fafa644416`. Existing specifications, timeline and status addenda remain unchanged. This is planning only, not an implementation task completion or authorization to alter a locked contract.

The five slices cover source/consumer integration, positive qualified memory, public SDK/query explanations, minimal scoped context/invalidation, and cold acceptance. Homewalk H-12 producer bridge and Engram E-15 public SDK are explicitly allocated without double counting; later planner/physical acceptance is excluded. The engineer-week sums remain provisional judgment (6–10 optimistic, 10–17 working, 19–30 downside), not measured velocity or an implementation percentage. No calendar estimate is supplied without owners, capacity and a critical path. Other-laptop capture/consumer availability, qualification decisions and MinIO remediation remain unresolved.

Prior scope review identified compiler allocation, omitted SDK ownership and unsupported calendar precision. The corrected proposal resolves those concerns; a later delivery-provenance correction accounts for PR 207’s delivery without inventing effort savings. This durable candidate has not yet received its own final two-axis review. External source/review hashes and frozen bodies are retained in `/tmp/engram-r1-planning-delivery-20260911/`.

No code, dependencies, generated contracts, protocol, approval or previous planning documents were changed. No runtime, Cargo, DB, hardware or full format/lint/test gates were run for this planning-only task. Any narrow documentation validation is recorded separately and does not qualify product behavior.

Narrow repository-aware links for the two new documents and `git diff --check` passed. No full documentation build or runtime suite was run.

## Final document review and validation checkpoint

The earlier pending statements describe preparation. Both independent reviews below report zero findings on the original three-file freeze. Canonical `scripts/docs.sh links` subsequently passed repository links, both documentation self-tests and strict MkDocs in 5.838 seconds with those source hashes unchanged. Exact log SHA256: `ea4d017c7403877699613aaffedaaa002e4ade75aecb6e89616d6f2d9c59be8d`. It used actual base 5636cf48/dirty 1 metadata, an isolated uv cache/environment and external site output. This establishes documentation consistency only, not implementation, hardware or forecast accuracy.

### SPEC_REVIEW.md

Exact SHA256: `0f8eb0190964d72fc145ad7fe1f9338af6800aa5e77c25f475a1c1f6d932e59e`.

```text
# R1 remaining-work planning — Spec review

**0 actionable findings.** Reviewed the three frozen candidate bodies, including both untracked documents, against `5636cf48ba2d30bfd0ac65b2c6a0a4fafa644416`. All hashes match the freeze; the ledger preserves its full base prefix. Prior specification/timeline/status documents are not replaced.

The user requested additive product planning, remaining progress and parallel estimates without coding, with the other laptop unavailable. This supplement provides bounded residual R1 slices while preserving the existing full integrated specification. PRODUCT_SPEC release R1 requires “Real taught object can be imported, reviewed, queried and explained after client/service restart”; the proposed source, positive qualification, public consumer, minimal context/invalidation and cold-acceptance slices track that requirement without claiming it is already achieved.

Campaign Gate A explicitly says “Finish H-12 against E-15’s public SDK.” The supplement allocates the producer bridge to slice 1, Engram public SDK/consumer to slice 3 and cross-repository cold proof to slice 5. This resolves omission/double-counting risk while admitting those internal allocations are provisional rather than independently sized. A02 distinct semantics and A12 revocation constrain the minimal context allocation; broader planner/physical acceptance remains separate, consistent with R1’s release exclusions. No canonical authorization state or acceptance criterion is redefined.

Arithmetic is correct: optimistic 6–10, working 10–17 and downside 19–30 focused engineer-weeks. Ranges are explicit judgment including tests/review, exclude external waiting and are not divided by agent count. With absent staffing/critical-path evidence, withdrawing the earlier calendar forecast is appropriate. Historical cumulative delivery-plan dates remain historical rather than a claimed remaining schedule.

The estimate separates actual positive capture/consumer qualification from reusable internal owners and source-census counts. It refuses an unsupported engineering-completion percentage and distinguishes a future named acceptance-case fraction. Laptop availability, participant/model/policy decisions, unaccepted lineage RFC and failed MinIO security acceptance remain visible constraints. No new implementation, approval, production release or parity claim is introduced.

No repository edits, runtime, Cargo, DB operations or checks were executed during this review. This planning review does not validate estimated effort against measured velocity or approve dependent implementation.
```

### STANDARDS_REVIEW.md

Exact SHA256: `9041cd5c9b145d75bc4733c3ac4b123071ab29f625eda222e62a4ac2c437575c`.

```text
# R1 planning candidate — Standards review

**0 demonstrated Standards violations.** Exact base5636cf48ba2d30bfd0ac65b2c6a0a4fafa644416; reviewed actual ledger diff and both full new documents. All three hashes match source-freeze.json (SHA256 `20203fad6edeff9d1fa1b85c431ad78011649496e16c7e455ce3e82a0aa330ea`).

Applied AGENTS.md source-of-truth/delivery rules, CONTRIBUTING.md append-only history, documentation/evidence and approval boundaries, PR template, issue routing and the full code-review smell baseline. This is a user-assigned planning objective, not inferred permission to start dependency-blocked canonical implementation.

`R1_REMAINING_WORK_ESTIMATE_2026-09-11.md`: preserves canonical R1 and broader-platform acceptance boundaries. It incorporates the independently requested H-12/E-15 owner allocation, minimal R1 versus later planner distinction, and withdrawal of the unsupported elapsed forecast. Ranges are explicitly provisional judgment, with no claim of independently validated sizing, measured velocity, percentage or staffing commitment. The current5636/PR207 delivery correction is present; dependency delivery is not converted into invented effort savings. Source/UNKNOWN/public-owner limitations and unaccepted RFC/device/MinIO gates remain explicit.

`PLAN-r1-remaining-work-20260911.md`: accurately describes additive scope, provenance and pending independent review at author freeze. Input/review artifact hashes independently match inputs.json; the final antecedent review supports the reported scope/arithmetic correction, without certifying the numerical forecast. Narrow link receipt/log integrity verified; no broader docs build/runtime success is claimed. External provenance will need durable retention for final delivery.

`docs/engineering-ledger.md`: exact fullbase prefix preserved, with an additive entry only. Independently byte-compared all11 previously tracked integrated-planning files against5636: unchanged. No code, dependencies, generated contracts or policy edits occur.

No relevant heuristic smell. Documentation-only skipped gates are explicit; final signed delivery and review recording remain coordinator-owned. No repository edits, tool/runtime checks, Cargo or DB execution during review; only read-only source/receipt/hash inspection.

Reviewer disclosure: this agent authored the antecedent exploratory estimate. This review checks a separately authored repository adaptation against documented Standards and preserved independent scope critique; it is not independent empirical validation of its effort estimates.
```
