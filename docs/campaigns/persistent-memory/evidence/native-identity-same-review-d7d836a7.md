## Standards

Reviewed `git diff 9ade08b8257e5e547d5f23b0d7c0c5c54e7dc706...d7d836a78610507ea3aceba7219b0b9bc6ac432e` read-only. Commit: `d7d836a7 feat(homewalk): consume corrected SAME with owned database cleanup`.

**Documented-standard violations: none found.** The user-bounded objective satisfies the dependency exception in `AGENTS.md:22–23`; canonical M2-010 remains TODO. The commit has the required DCO sign-off. No `gen/`, protocol schema, migration, dependency or model-weight changes appear. API/client documentation, task report and append-only ledger explain additive compatibility, current authorization, immutable history, rollback, qualification limits and resource ownership. HUMAN/source/controller checks remain in the owner transaction; negative storage fixtures restore guards before public calls.

**Evidence boundary:** `AGENTS.md:27–31` and `CONTRIBUTING.md` require root gates and acceptance evidence. Final root lint/test are explicitly pending in `docs/task-reports/E-05-homewalk-identity-same-20260915.md:114–115`; this is an outstanding delivery requirement, not a false passing claim or an identified implementation defect. I independently verified the 154 archive members against every recorded size and SHA-256 and verified the archive digest. Narrow receipts preserve REDs, correction/restart GREENs and owned-resource checks. I did not rerun builds, Docker or tests. Final root receipts and review disposition must be recorded before claiming the completed checkpoint.

**Judgment call — possible Duplicated Code (low):** `services/hub/src/homewalk/identities/mapping/effects/current.rs:62–73,90–102` repeats the SAME decision check and target conversion: `EntityId::from_bytes(` followed by `target_entity_id.as_slice().try_into()`, then insertion into the lock set. A small shared conversion helper could prevent these paths drifting; preserve their distinct `InvalidEnvelope` versus `AccessDenied` error classification. This is optional, not a documented-standard breach. The shared canonical-read extraction otherwise reduces duplication; no other actionable baseline smell was found.

Standards: 0 hard violations, 1 low-priority heuristic; final root validation remains pending.

## Spec

Reviewed `9ade08b8257e5e547d5f23b0d7c0c5c54e7dc706...d7d836a78610507ea3aceba7219b0b9bc6ac432e` (`feat(homewalk): consume corrected SAME with owned database cleanup`). HEAD matched the fixed commit and the worktree was clean at review completion.

**No actionable Spec findings** within this bounded slice: no missing requirement, unrequested behavior, or incorrect implementation identified.

The correction follows the RFC requirement to act within “one caller-owned transaction” and “Preserve all immutable history” (`docs/rfcs/proposed-atomic-identity-correction.md:13–17`). The receiver composes canonical reversal and resolution owners, retains the original observed Entity and MODEL distribution, and validates the compensation’s HUMAN Event, actor and exact evidence Segment. The unchanged migration0035 still enforces the atomic replacement’s final projection, scope and Claim sets. Original Claims and import bytes are not rewritten.

Current reads authenticate both signed mapping effects and retained HUMAN reviews, reconstruct both source-bound hypotheses, and validate resolution/merge bindings. Projection locks include authenticated original and replacement targets in global EntityId order. Retry reopens this history and current mutation authorization; a later canonical reversal does not reapply the correction, matching “The final canonical projection is not reset by exact retries of older history” (RFC:53–54).

The Docker changes extend existing owned-container cleanup and preserve named restart-volume ownership checks, consistent with the user’s explicit cleanup request.

This was read-only source review, not a new test run. Final root gates are explicitly pending in the task report:114–115. Further cycles, teaching through corrected SAME, empirical observation qualification and Homewalk-owned joint acceptance remain declared incomplete (task report:119–123); this review does not establish integration completion.

Spec: **0 findings**; no worst issue identified.

Review disposition: the optional target conversion duplication remains explicit because the two short conversions preserve different malformed-input versus retained-history error classifications. No shared abstraction is needed for this bounded change. The subsequent test-only import, naming, enum-match and future-size fixes require follow-up review.

Standards: 0 hard violations and 1 optional low-priority heuristic. Spec: 0 findings. Final root validation remains pending.
