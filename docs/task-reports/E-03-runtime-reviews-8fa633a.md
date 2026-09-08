# E-03 reviewed runtime: independent source reviews

The two independent reviewers examined clean `8fa633a` against actual main
merge-base `8488338` concurrently. Neither authored this implementation or ran
the coordinator's runtime gates. The following reports are retained verbatim.

Archive: `docs/campaigns/persistent-memory/evidence/8fa633a-independent-reviews.tar.gz`,
2783 bytes, SHA-256 `215aef027aadbb6ff543bb06750a2cd029d390c1f710a9fa24e8099db54a6c10`.
Both exact review files and their manifest were extraction-verified.

## Standards

Standards review: 0 confirmed hard violations; 2 nonblocking heuristic observations.

Scope: clean `8fa633aafe253aa673f9728973b8536e9346b8a6`; verified merge-base `8488338cd957e4026722558edaf4d3eb5f3de21a`; exact command `git diff 8488338cd957e4026722558edaf4d3eb5f3de21a...8fa633aafe253aa673f9728973b8536e9346b8a6`. Independently captured commits: `8fa633a 4815716 74e8f80 93f0941 98fa1c4 6345c62 4ca0c2e 81ba0c0 78780f8 babb83d 94f8f2e 393834a a0c6c83 9dd564c`.

- Possible Duplicated Code: `tests/homewalk_demo/generate_native_mapping.py:30` and `generate_native_mapping_second_view.py:31` both rebuild the assertion, decode the installation descriptor, and repeat `for field, name in ((3, "verifier_artifact"), (20, "export_policy")):` with identical protobuf artifact serialization. A shared fixture-generation helper would keep descriptor rebinding changes together while leaving independent verification oracles separate. This is a maintenance judgment, not a documented-standard breach.
- Possible Primitive Obsession: `services/hub/src/homewalk/admission/native/mapping.rs:263` selects SUBJECT with `d.slot == 1`. The canonical `HomewalkIdentitySlot` enum already names this domain value (`proto/engram/v1/homewalk_review_inputs.proto:24`); `HomewalkIdentitySlot::Subject as i32` would expose the exact receiving restriction. Current behavior matches the contract; this is not a correctness violation.

Required-standard audit: `AGENTS.md` delivery rules and `CONTRIBUTING.md` tests/compatibility/safety/provenance rules are supported by focused security, rollback, retry, process, history and lookalike tests; operational contracts and append-only ledger/report additions disclose limitations. All 14 commits have DCO sign-offs. The diff changes no original migrations 0001–0036, generated bindings, canonical graph/requirements/product spec, or recovered campaign sources. Migration 0037 and schema version 37 are additive; its refusal and historical compatibility tightening are documented. Six new evidence-archive SHA-256 values match their reports. No new dependencies or model weights appear.

Evidence boundary: final clean formatting/lint/test and explicit persistence receipts remain pending in the coordinator's concurrent gate. This reviewer performed read-only inspection and hash/identity checks, not those runtime gates. The reports explicitly retain REVIEW_PENDING, unqualified projection, missing SAME/Claim/reversal work, and unrun native/device/cross-repository acceptance; these are disclosed bounded-scope limits, not falsely completed acceptance.

## Spec

Spec review: 0 findings in the authorized bounded slice.

Reviewed clean HEAD `8fa633aafe253aa673f9728973b8536e9346b8a6` against independently verified merge-base `8488338cd957e4026722558edaf4d3eb5f3de21a`, using `git diff 8488338cd957e4026722558edaf4d3eb5f3de21a...8fa633aafe253aa673f9728973b8536e9346b8a6`. The diff is nonempty. Independent `git log base..HEAD --oneline` captured these 14 commits: `8fa633a 4815716 74e8f80 93f0941 98fa1c4 6345c62 4ca0c2e 81ba0c0 78780f8 babb83d 94f8f2e 393834a a0c6c83 9dd564c`.

(a) Missing/partial requirements: full campaign acceptance remains open, as declared. Original E-04 requires “A repeated session and a second view resolve to the same reviewed identity” and “A reversal restores the correct claim lineage without rewriting old evidence” (`sources/DEMO_TASKS.jsonl`, E-04). Native SAME with real affected Claims and native correction/reversal are unfinished; the receiving specification explicitly keeps them pending (`specs/homewalk-demo/v1/native-reviewed-mapping.md:62–67`). E-05's source validators/qualified Claims and projection are also unfinished, expressly “NotImplemented” (`docs/rfcs/proposed-homewalk-generic-projection-refusal.md:101–105`). These are known remaining campaign gates, not defects of the separately authorized prerequisites. Import retains REVIEW_PENDING, consistent with “COMPLETE means all required stages are verified” (`sources/INTERFACES.md:41`).

(b) Unasked scope creep: none identified. Separate HUMAN admission, explicit startup, native SUBJECT/OBJECT effects, lookalike coverage and additive refusal migration fit the assigned scope. Canonical sources/statuses and protocol/generated files are unchanged.

(c) Apparently incorrect implementation: none identified. Traced exact HUMAN wire/signature/role/scope admission and final authorization; native original-byte/selected-parent bindings, canonical MODEL hypothesis/HUMAN resolution, privacy and consent rechecks; and generic projection refusal across unchanged, rebuild, world-read, correction and deferred SQL paths. No new path was found that grants qualified Claims, accepted Homewalk Beliefs, consent or physical Authority.

This is an independent source review. No runtime tests were executed by this reviewer; the coordinator's clean fixed combined gates are separate evidence. The reviewed checkout was not modified.

## Coordinator disposition

Standards: 0 hard violations and 2 nonblocking heuristic observations; worst
within that axis is maintainability, not correctness. Spec: 0 findings.
The exact fixed revision is left unchanged for its integrated gates. The named
SUBJECT enum can replace the numeric comparison when the Claim-composition
followup touches that same owner. Fixture-generator extraction is deferred;
independent verification oracles must remain independent. Neither observation
is discarded or described as a clean zero-observation review.

Full campaign acceptance, unavailable external qualification and the frozen
runtime gate remain separate from these source-review conclusions.

After these reports were finalized, the coordinator's full gate found the
missing generated 0037 schema snapshot. Regenerating it exposed two old
security-fixture positives running without the now-required scoped app context.
The original reviewer reports remain unchanged; neither source review is
retroactively represented as having found these integration omissions. The
fixes require their own review and a new clean fixed full gate.
