# Standards review: draft sequence 26

Fixed scope: `git diff 0791790399ed66b3636df8a31a29f46112928208...8a73a1df`; one commit, `8a73a1df Add canonical simulation execution history and presentation ordering contracts`. Read-only review against AGENTS.md, CONTRIBUTING.md, the PR template, SW-01 report, source-v1 INTERFACES.md and SW-01/SW-09/SW-12 tasks. No shared environment mutations or new execution/provider claims.

## Hard standards and evidence findings

No new hard violation found in this bounded contract checkpoint.

- AGENTS.md requires canonical sources and regenerated bindings. The additive proto is the source; four language outputs, the candidate descriptor, OpenAPI generation and Rust/C++ imported canonical action bindings change together. The public Rust `engram_core::demo` path remains available. WorkerIntent does not acquire authority fields, and execution history remains outside model-facing HTTP schemas.
- CONTRIBUTING.md requires compatibility and provenance evidence. Independently compared all nine earlier `.pb` vectors and JSON cases against the fixed base: unchanged. Verified the evidence archive digest and every one of its 55 manifest entries. The retained final SW-01 log reports 16 passing tests, including actual four-language golden roundtrips; the retained candidate protocol check exits zero with its negative controls. These are inspected receipts, not tests rerun by this reviewer.
- The changed odometry decoder has a public-seam regression for signed finite yaw rates and rejection of NaN/infinity. Sequence/configuration additions are accurately described as contracts, with publisher/transport enforcement still pending.
- The commit has DCO sign-off; its task report and ledger retain failed development attempts and explicitly distinguish wire tests from authorization, physical success and G1/LIVE acceptance.

The delivery requirement “then `just fmt`, `just lint`, and `just test`” remains outstanding for the combined implementation at this revision. The report explicitly acknowledges that gap; it is an integration delivery obligation, not evidence that this checkpoint already passed those root gates. Runtime owner authorization/admission and browser qualification similarly remain pending.

## Heuristic smells

No material, non-tool-enforced smell found. The Rust package nesting is required by generated cross-package references; explicit golden vectors are reviewable fixture data rather than speculative abstraction.

Standards: zero new hard defects; one openly pending combined delivery-gate obligation. Heuristic findings: zero.
