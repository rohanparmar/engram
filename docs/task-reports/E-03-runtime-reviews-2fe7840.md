# E-03 corrected runtime: independent source reviews

The original [runtime review](E-03-runtime-reviews-8fa633a.md) remains unchanged.
These followups cover only fixed `8fa633a...2fe7840`. Standards and Spec were
independent; the final Standards integrity verification ran concurrently with
Spec. Neither reviewer authored the correction. Reports below are verbatim.

Archive: `docs/campaigns/persistent-memory/evidence/2fe7840-independent-reviews.tar.gz`,
3928 bytes, SHA-256 `1250d79202b66cb1f0567d27bf80142386e29068f8f370b0a23f2dec8839c38c`.
All three exact reports and their manifest were extraction-verified.

## Standards

Standards review: 0 confirmed documented-standard breaches; 0 baseline smell findings.

Scope: clean `2fe78406c4919ffa3315a21c9d011e1db3604010`, fixed point and verified merge-base `8fa633aafe253aa673f9728973b8536e9346b8a6`; nonempty command `git diff 8fa633aafe253aa673f9728973b8536e9346b8a6...2fe78406c4919ffa3315a21c9d011e1db3604010`. Commits: `27035c6`, `9c1639b`, `2fe7840`. This review covers only the correction, not the earlier runtime slice.

- `db/schema.sql`: 584 additive lines restore the generator-owned reference required by M0-007's “Schema matches the checked-in reference snapshot” and `db/README.md`'s Reference snapshot contract. All five added function bodies exactly match unchanged 0037; trigger, owner-policy and ACL additions preserve its documented privilege split. Accepted 0001–0036, 0037, migration receipts, runtime, protocol/generated/config files, canonical task/spec/requirements and recovered sources are unchanged. No new operational migration, public compatibility change, physical dispatch or consent rule is introduced.
- `tests/database_security.sql:2969,3028`: two explicit `engram_app` transactions supply the four existing context values through deferred commit. This follows the transaction-local scope rule in `db/README.md` Roles and row security, product specification Database isolation, and NFR-SEC-001. All 4,419 original lines remain in order; no assertion, expected SQLSTATE or fixture value was removed. Repeated setup is appropriate for these independent transaction boundaries, not a useful Duplicated Code finding.
- `specs/homewalk-demo/v1/manifest.json`: independently verified all 260 file hashes, including both corrected consumers. The snapshot hash is `9746b0854dc16f247aa584ba65d576dfb0bb946fb01a7975fb5199d097b7675c`.
- Task report, ledger and failed-gate archive satisfy `AGENTS.md`/`CONTRIBUTING.md` evidence, provenance and documentation rules for this checkpoint. The committed archive hash matches; all 19 payload hashes plus its manifest verify. Its seven receipts accurately retain the failed full gate. The separate author archive `f56a2134f190d65fb6cdae30ef407530541408b1979c620a796864f4119591f2` retains six attempts; log hashes match, and the complete migration/security harness records exit 0 after both original failures. All three correction commits have DCO sign-offs.

Evidence boundary: clean final formatting/lint/test and persistence gates are pending in the coordinator's lane; development success does not replace them or advance campaign/device/cross-repository acceptance. This reviewer performed read-only source, identity and archive checks; no runtime gates were rerun and the fixed checkout was not changed. All twelve required smell heuristics were considered; tooling-enforced checks were not duplicated.

### Supplemental integrity verification

Supplemental Standards integrity review: 0 findings.

Reverified clean HEAD `2fe78406c4919ffa3315a21c9d011e1db3604010` and exact nonempty diff `git diff 8fa633aafe253aa673f9728973b8536e9346b8a6...2fe78406c4919ffa3315a21c9d011e1db3604010`; commits remain `27035c6`, `9c1639b`, `2fe7840`. The original 317-word report is unchanged, SHA-256 `9dad625faed3b6793278fdd224dda5bf2e03c38b5a57c98e3a64db707ad933df`.

All 584 snapshot additions are accounted for by unchanged `db/migrations/0037_homewalk_projection_source_guard.sql` (SHA-256 `b6889500d12956a85554a046b819d343bd701cfead82885cb067c65e3d2cc878`):

- Five function bodies match byte-for-byte. Signatures/defaults, PL/pgSQL, fixed `pg_catalog` search path and invoker/definer attributes match after ordinary dump normalization. Only `guard_generic_projection_sources` is SECURITY DEFINER. All five owners match migration-local `engram_owner` creation.
- Eight tenant/site-bounded owner SELECT policies match the source loop exactly; no application SELECT policy is added.
- Twelve AFTER-row constraint triggers match the source's ten-table loop and two legacy-history triggers. Event sets, deferrability, initial deferral and function targets match.
- Five PUBLIC revocations and six helper app/readonly grants reproduce the final source privileges. FUNCTION `ALL` is the dump spelling for EXECUTE; omitted redundant app/readonly revocations confer no grants. Both trigger functions remain unavailable for direct app/readonly invocation. No unexplained SQL remains.

The fixture change preserves execution context, not merely text. Unchanged `admin_file` invokes `psql --no-psqlrc --username postgres --set ON_ERROR_STOP=1` without an enclosing transaction. `RESET ROLE` at line 2724 restores postgres. New transactions at lines 2971–2989 and 3029–3045 each contain exactly one original positive INSERT; both COMMIT before subsequent negative probes. `SET LOCAL ROLE` and all four GUCs therefore expire before those probes. The unchanged SECURITY INVOKER `expect_error` still executes its original SQL and enforces exact SQLSTATE. Static comparison preserves role, transaction presence and local context for all 81 error probes and 73 assertions.

Reproducible read-only verification: `ruby /tmp/engram-runtime-fix-standards.teuJD5/supplemental-audit.rb` — exit 0. No Spec findings were inspected, no runtime gates were run, and the fixed checkout remains unchanged. Final runtime acceptance remains separate coordinator evidence.

## Spec

Spec followup review: 0 findings in the correction.

Independently verified clean HEAD `2fe78406c4919ffa3315a21c9d011e1db3604010`, base/merge-base `8fa633aafe253aa673f9728973b8536e9346b8a6`, nonempty `git diff 8fa633aafe253aa673f9728973b8536e9346b8a6...2fe78406c4919ffa3315a21c9d011e1db3604010`, and commits `2fe7840 9c1639b 27035c6`. This reviews the six-file correction separately from the earlier runtime review.

(a) Missing/partial requirements: none newly identified for this correction. M0-007 requires “Schema matches the checked-in reference snapshot” (`Engram_Agent_Task_Graph_v1.0.yaml:378`). The correction supplies the missing 0037 snapshot objects using the documented regeneration workflow (`db/README.md:162–170`). Clean combined runtime gates remain the coordinator's pending evidence. The original E-03/E-05 campaign gaps remain expressly deferred: “Qualified Homewalk source validators and projection remain NotImplemented” (`docs/rfcs/proposed-homewalk-generic-projection-refusal.md:101`). No COMPLETE, native/device, empirical or cross-repository acceptance is inferred.

(b) Unasked scope creep: none. Changes are the generated reference snapshot, scoped positive-fixture setup, two consumer hashes and retained failure/report evidence. The failed 8fa633a gate remains recorded as failed; its archive hash matches the report.

(c) Apparently incorrect implementation: none identified. Independently compared all five added snapshot function bodies against unchanged migration 0037; they match exactly. Inspected the added trigger, ownership, SELECT-policy and function-ACL definitions against that migration. Accepted migrations, runtime code and canonical source documents are unchanged.

The security-fixture diff adds 17 lines and removes none. Original insert values and negative assertions remain intact. Both positive inserts now commit inside explicit tenant/site/actor/purpose `engram_app` transactions, satisfying the guard's requirement for an “actual visible, same-scope v0 current parent” (`docs/rfcs/proposed-homewalk-generic-projection-refusal.md:86–88`). No trigger disabling, privileged bypass or expected-error weakening was introduced. Both changed consumer hashes match their actual files.

Source review and read-only consistency checks only; no reviewer runtime gate was executed. The fixed checkout was not modified.

## Coordinator disposition

Standards: 0 documented-standard breaches, 0 heuristic findings; no worst issue.
Spec: 0 findings; no worst issue. These are source-review conclusions, not
runtime acceptance. The [fixed gate report](E-03-runtime-gate-2fe7840.md) separately
records the actual formatting, lint, persistence and full-test receipts.
