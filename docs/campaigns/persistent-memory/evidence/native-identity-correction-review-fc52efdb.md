# Native identity correction independent review

Both reviewers used fixed HEAD `fc52efdbe89f3036558e3c3f925fbc2ae333ec3f` and base `9cd0d19f225fbc1b6005b88c65c18f6eac13c5af`. They performed independent read-only reviews; neither ran tests or modified the repository.

## Standards

Reviewed `git diff 9cd0d19f225fbc1b6005b88c65c18f6eac13c5af...HEAD` at fixed HEAD `fc52efdbe89f3036558e3c3f925fbc2ae333ec3f` (one signed-off commit). HEAD, merge-base and clean worktree were verified before and after review. No narrower AGENTS.md/CLAUDE.md instructions were found in changed subtrees.

No documented-standard implementation violations found within this bounded correction slice.

- **Possible Mysterious Name — P3, judgment only:** `services/hub/src/homewalk/admission/native/qualification.rs:288-299` introduces `let result = ...`, then `review_hypothesis = result.2; (result.0, result.1)`. The corresponding return type in `identities/mapping/effects/current.rs:82-89` adds an unnamed `Option<Uuid>` beside the state and current identity. Destructure into named `state`, `current`, and `hypothesis` bindings so the correction-aware hypothesis cannot be confused with another canonical UUID. This is an optional readability improvement, not a documented-rule violation.

**Delivery evidence remains open, independently of code findings.** `AGENTS.md:27-33` and `CONTRIBUTING.md:61-72` require narrow checks plus final `just fmt`, `just lint`, `just test`, exact receipts and truthful acceptance boundaries. The report records staged RED/GREEN runs and pending final gates/review/publication; the coordinator reported fixed-source formatting and targeted Inspector Clippy passed, with full lint/test still pending at review start. Retain their terminal fixed-revision results before declaring delivery complete. I did not rerun heavy tests.

Coverage reviewed includes canonical compensation, immutable import/history, exact evidence association on read/retry, controller/HUMAN revocation, installed SDK response binding, committed response loss, receiver/PostgreSQL restart, and owned-resource cleanup. Public HTTP/SDK contracts and task/ledger documentation were updated. Current author/controller checks surround the write transaction; existing canonical owners and scoped evidence validation remain authoritative. No generated binding, migration, dependency, retention/consent rule, physical dispatch or stable EMP release changed. DCO is present. Both evidence archives match their declared SHA-256 values; every listed file verifies (61 narrow files and 12 preparation files). Synthetic evidence, incomplete qualification, TODO canonical tasks, campaign approvals and Homewalk-owned joint acceptance remain correctly separated.

Standards total: 0 hard violations, 1 optional P3 smell; final delivery evidence pending.

## Spec

Fixed HEAD: `fc52efdbe89f3036558e3c3f925fbc2ae333ec3f`.
Verified base: `9cd0d19f225fbc1b6005b88c65c18f6eac13c5af`.
Diff: `git diff 9cd0d19f225fbc1b6005b88c65c18f6eac13c5af...HEAD`.
Commit: `fc52efdb feat(homewalk): consume HUMAN native identity reversals`.
HEAD and clean worktree were verified before and after the read-only review.

No actionable Spec findings in the documented original native SAME-to-UNRESOLVED slice; no unrequested behavior identified.

FR-ID-003 requires that an "Incorrect merge can be reversed without deleting prior events" (`Engram_Requirements_v1.0.yaml:149-151`). The new path uses the existing canonical reverse-merge and resolution owners inside the encompassing transaction, retaining the observed Entity and original import while appending the Split, hypothesis, resolution and mapping (`services/hub/src/homewalk/admission/native/identity_review.rs:81-233`; `services/hub/src/homewalk/identities/mapping/effects/correction.rs:184-234`). The canonical hypothesis still comes from the retained MODEL distribution; the canonical split owner retains its affected-Claim guards.

The contract says a correction "retains its candidate/source binding" and holds "current REVIEW and controller IMPORT grants" (`specs/homewalk-demo/v1/native-import-client.md:23-28`). Shape comparison, original-source reopening, exact HUMAN Event/Segment verification, shared normalization validation, identity locks and final authorization checks support those requirements. The read path returns the new unresolved hypothesis; retries validate the signed predecessor/effect and exact compensation evidence without resetting projections or repairing a missing existing association.

The empty POST and installed SDK's caller expectations agree with the OpenAPI and shared client contract. Inspection covered the configured-receiver, response-loss, receiver/database restart, no-reseed and revocation test paths; this reviewer ran no tests and does not elevate their synthetic inputs to empirical qualification.

The original assignment also requires positive scoped observation qualification, further correction coverage and Homewalk-owned real producer LOOP-A/LOOP-B acceptance. These remain explicit open work in `docs/task-reports/E-05-homewalk-identity-correction-20260914.md:151-167`, rather than completion claims or defects introduced by this bounded candidate. Final root gates remain the parent's delivery responsibility.

Spec: 0 findings; no worst issue identified within this slice.

Coordinator disposition: the optional Standards P3 is addressed by named tuple destructuring. The two installed-test futures found by the subsequent root lint are boxed at their test entry points. Complete workspace Clippy passes after these changes; final source follow-up and full root test evidence remain pending.

Initial review totals: Standards 0 hard violations and 1 optional P3 naming smell; Spec 0 findings.
