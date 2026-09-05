# E-02–E-05 original requirement delta

Fixed source: `094122a57bf0f542dd22ab4647af7afd664ccc27`, read through Git
blobs in `/tmp/engram-native-contracts.akTHwH`. This is a read-only traceability
inventory, not independent review of the model implementation. No tests or
generation ran in this audit. The coordinator's final fixed gate was still in
progress when assigned; no result from that gate is inferred below.

Coordinator delivery update: the subsequent [fixed gate](evidence/094122a.json)
passed all thirteen commands, including 73 PostgreSQL scenarios and explicit
persistence7. The [integration report](../../task-reports/E-03-parallel-integration.md)
records that later result and review closure. The audit's original timing notes
below are historical; none of the remaining acceptance is promoted by the gate.

The 24 rows below preserve the original array order: I1–I3 are
`implementation_changes`; A1–A3 are `acceptance`. Authoritative task source is
`docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl`, lines 7 (E-02),
9 (E-03), 13 (E-04), 16 (E-05). Original PROPOSED records and C-01's 304-row
reconciliation remain untouched. “Tested” means an explicitly reported local
synthetic owner/contract test, not acceptance of the entire row or fresh test
execution by this auditor. “Not run” applies to absent end-to-end or external
evidence; missing Engram code is not mislabeled an external blocker.

## Source and evidence index

- **S2:** `services/hub/src/homewalk/admission/postgres.rs:284` (`issue`),
  `:347` (`authorize`), `:380` (`append_source`), `:469` (`revoke`);
  `services/hub/src/homewalk/admission.rs:54–110,152–205` (five distinct
  capabilities, role ceilings, secret/header handling);
  `services/hub/src/http/homewalk.rs:32–35` (the four v1 routes).
  **R2:** `docs/task-reports/E-02.md:184–192` row inventory and its
  “Clean-6aa34c0 final verification” section; `tests/homewalk_demo/e_02.sh:1–14`.
- **MB:** `services/hub/src/homewalk/model_bindings.rs:193–347` (explicit
  local registration/read owner, transaction helper); `db/migrations/0032_homewalk_model_bindings.sql`;
  **RM:** `docs/task-reports/E-02-model-bindings.md:13–33,107–152,167–174`
  (implemented limits, four PostgreSQL/contract checks, unimplemented integration).
- **S3:** `services/hub/src/homewalk/admission/imports.rs:69,96,147–187,197,330–341`
  (catalog composition, v1 reconcile/get, pending/quarantine behavior);
  `db/migrations/0031_homewalk_import_journal.sql:8,28,54,69` (source attribution,
  imports, permanent keys, ordered receipts).
  **R3:** `docs/task-reports/E-03.md:8–17,87–113,117–143` and
  `tests/homewalk_demo/e_03.sh:1–12` (seven owner/HTTP/MCAP tests).
- **S4:** `services/hub/src/entities/postgres.rs:738,815` (caller-transaction
  Entity/hypothesis bodies); `services/hub/src/identity/mod.rs:383,571`
  (resolution/reversal); `services/hub/src/entities/transaction_tests.rs:39,49`
  and `services/hub/tests/identity_retry_postgres.rs:136–183` (transaction and
  two-waiter retry tests). **R4:** `docs/task-reports/E-04.md:7–38,42–88,110–117`;
  `tests/homewalk_demo/e_04.sh:1–8`.
- **S5:** `crates/engram-core/src/homewalk_review.rs:19–44,91` (pure correlation,
  retained pending qualification obligations);
  `services/hub/src/homewalk/admission/review.rs:48–153` (current-controller
  retained-source resolution, imported and all native-document ordinals);
  `crates/engram-core/tests/homewalk_review_contract.rs:249,281` (identity is not
  teaching; five outputs retain one declared selection).
  **R5:** `docs/task-reports/E-05.md:14–45,80–105,107–147,190–241` (core9,
  four PostgreSQL regression cases, native-selector RED/GREEN and limitations).
- **RI:** `docs/task-reports/E-03-parallel-integration.md:12–23,26–55,57–89`
  records signed lane revisions, independent review closure, merged prerequisites
  and the still-pending integrated fixed gate. Its results do not supersede
  external/captured acceptance requirements.

## E-02 — scoped sources and admission

| Original row / requirement | Implementation delta | Evidence and remaining boundary |
| --- | --- | --- |
| E-02.I1 Exact capture/review/MODEL schema identities, explicit actors and signed wire | Implemented Engram-local draft ingress. Adds MODEL assessment/BRIDGE assertions and separate trusted local model binding; existing five source registrations remain separate from binding registration. | S2/MB; R2/RM report signed HTTP/store admission, exact retries, immutable roles, policy, receipt corruption and concurrency checks. Actual Homewalk actor/key provisioning and Swift/capture serialization NOT_RUN. |
| E-02.I2 Server tenant/site/actor/purpose plus separate import/review/evidence/memory/simulator capabilities | Partial: server scope and all five durable capability kinds/issuance exist. Import/review are routed; downstream evidence/memory/simulator integration and operator provisioning workflow remain incomplete. | S2/R2. Scope, role, expiry, revocation and final-commit denial are locally tested. An enum/grant is not a working downstream permission path. |
| E-02.I3 Explicit non-production admission; prohibit hardware identities | Implemented local-only boundary with explicit pin, empty default simulator allowlist and closed generic simulator ingestion. | R2, local profile and signed robot/scope negatives; no physical deployment or hardware acceptance. New registrar does not provision any identity/key (RM). |
| E-02.A1 Cross-site/spoofed/expired/revoked/unsupported denial | Implemented/tested at local ingress seams; broader acceptance remains partial. | R2 and named cases in e_02.sh: valid re-signed wrong scope/actor, unsupported schema, current grants, observed revocation/expiry races. Homewalk transport acceptance NOT_RUN. |
| E-02.A2 MODEL cannot author HUMAN review or grant permission | Implemented/tested local role ceiling; no Authority/grant-issuance HTTP route. Binding adds independently tested MODEL-versus-configured-SERVICE rejection. | S2/MB, R2/RM. HUMAN review capability is not registrar status. No cross-repository or actual model execution claim. |
| E-02.A3 No tokens in URLs/logs/prompts/receipts | Implemented header-only, redacted secret/error/debug and fingerprint-only persistence boundaries; locally checked. | S2/R2. Actual Homewalk logs/prompt construction were not exercised, so universal end-to-end acceptance is NOT_RUN. |

## E-03 — durable import transactions

| Original row / requirement | Implementation delta | Evidence and remaining boundary |
| --- | --- | --- |
| E-03.I1 Public verified-session contract and evidence/candidate/projection tracking | Partial: real v1 POST/GET journal and source-byte stage; v2 declared contract plus local review/model read prerequisites. | S3/MB/S5, R3/RI. No routed v2 verified-native-session registration, candidate/identity/Claim stage or projection-ready completion. Native runtime inputs remain NOT_RUN. |
| E-03.I2 Reuse Event/evidence/MODEL PROPOSED-Claim admission; add next-migration key/receipt journal | Partial overall: canonical Event/evidence reuse and migration0031 journal implemented/tested. Model binding and identity transaction helpers now reusable. | S3/MB/S4; R3/RM/R4. No E-03 MODEL NewClaim translation/append or transaction composition yet; binding resolution does not itself create Claims. |
| E-03.I3 Persist stages across failure; evidence before projection; COMPLETE only after all stages | Partial: STARTED/EVIDENCE_PENDING/quarantine and durable receipt history; selected MCAP verification precedes any future Claim effect. COMPLETE is intentionally unreachable. | S3/R3 report I/O timeout, missing/changed bytes, final-grant-expiry rollback and reconnect. Native/review/identity/Claim/projection stages are missing code; their stage recovery is NOT_RUN. |
| E-03.A1 Same import before/after restart gives one session/effect set | Locally tested journal reconnect/alias keys and model-registration cold retry; full import acceptance partial. | R3/RM. Import store reopen retains its catalog Arc, not a full Hub process restart. Complete downstream effects/session import plus Homewalk restart NOT_RUN. E-01 general restart does not replace this scenario. |
| E-03.A2 Changed bytes conflict; interrupted import resumes recorded stage | Implemented/tested for permanent journal keys, producer/scope conflicts, source arrival, concurrent resume and MCAP pending recovery. | S3/R3. Newly added model exact/concurrent retry is only a prerequisite. Failure injection across not-yet-implemented downstream stages remains NOT_RUN. |
| E-03.A3 Missing/hash-mismatched evidence produces no Belief | Tested negative at real-file MCAP import seam: absent bytes/ordinal remain pending; changed bytes quarantine; no Claims/Beliefs. | R3:87–143. The complete positive qualified Claim/projection path does not yet exist, so this is partial safety evidence, not full reviewed-import acceptance. |

## E-04 — external mappings and reviewed identity

| Original row / requirement | Implementation delta | Evidence and remaining boundary |
| --- | --- | --- |
| E-04.I1 Persist scoped candidate/anchor to once-allocated UUID; never derive from label | Not implemented as Homewalk external mapping. Canonical Entity/hypothesis creation is now transaction-composable. | S4/R4. No external mapping table/owner or migration0033 exists (RI:65–66); prerequisite rollback tests do not persist candidate/anchor bindings. |
| E-04.I2 Reuse hypothesis/review/reversible merge for ambiguity/corrections | Partial: full existing canonical owner bodies extracted without changing wrappers; atomic caller composition now supported. | S4/R4 report commit/rollback, exact retry, HUMAN merge/reversal and lineage tests. Reviewed Homewalk import has not invoked the machinery. |
| E-04.I3 Retain NEW_ENTITY alternatives, reviewed mappings/source evidence; exclude simulator private IDs | Partial canonical retention; mapping portion not implemented. Pure assessment/review contracts retain alternatives and exact selections without inventing probabilities. | S4/S5, R4/R5. No mapping table means its simulator-ID exclusion and reviewed mapping persistence are not demonstrated. |
| E-04.A1 Repeat session/second view resolves same reviewed identity | NOT_RUN; required mapping/import integration absent. | R4:110–117. Canonical hypothesis retry is tested but is not a second-view Homewalk mapping acceptance scenario. |
| E-04.A2 Lookalike mugs separate or unresolved, never silently merged | NOT_RUN at campaign scenario. Existing canonical alternatives/threshold/visibility safeguards retained and synthetically tested. | S4/R4; pure correlation preserves unresolved/rejected reviews (S5). No lookalike captured-input or full imported-identity result. |
| E-04.A3 Reversal restores correct Claim lineage without rewriting old evidence | Partial: canonical synthetic merge/reversal transaction evidence is implemented/tested, preserving affected Claim IDs and exact old Claim bytes. | S4/R4:26–38. Homewalk reviewed mapping/source lineage composition and actual ambiguous-match reversal remain NOT_RUN. |

## E-05 — reviewed validators and projection

| Original row / requirement | Implementation delta | Evidence and remaining boundary |
| --- | --- | --- |
| E-05.I1 Admit distinct signed HUMAN review with exact candidate/evidence references | Implemented local typed admission; new pure all-or-none correlation and authenticated retained-source resolution bind candidate/batch/review/assessment/native selection inputs. | S2/S5, R2/R5 report actual signed-source PG checks, producer/Actor/current grant/policy and all ten native-document ordinal negatives. Typed identity review is not teaching or qualified observation. |
| E-05.I2 Observation/teaching validators: scope/type/time/geometry/independent roots/identity ambiguity | Partial prerequisite checks only: closed shape/scope/digest/selection correlation and pending obligations. Actual canonical qualification validators/receipts not implemented. | S5/R5:19–45,97–105. No measured clock/frame/geometry, independent media derivation, calibrated model or explicit predicate teaching contract. These require Engram code plus genuine input evidence, not invented tolerances/approvals. |
| E-05.I3 Hub reviewed-Claim lifecycle; exclude model-only accepted Beliefs | Not implemented as a reviewed-Claim lifecycle. Added local source resolver is read-only and creates no Claim/Belief/permit. | S5/R5:107–147; no v2 endpoint, validator receipt or projection composition. Keeping all proposals unqualified is necessary negative behavior, not a working positive lifecycle. |
| E-05.A1 Teacher supports ownership/preference; pixels cannot establish ownership | Partial negative contract evidence only; positive teacher-support path NOT_RUN/not implemented. | R5:31–45; S5 test:249. CONFIRM_NEW/CONFIRM_SAME are identity decisions; v1 lacks explicit predicate teaching attestation, and pixels cannot substitute. |
| E-05.A2 Five same-frame outputs retain one evidence root | Partial: core test retains one declared exact Event/ordinal selection for five assessments. Actual one-independent-root derivation remains NOT_RUN. | S5 test:281; R5:39–45,142–147. Resolver has not opened media bytes; opaque labels/selections are not evidence-root independence. |
| E-05.A3 No direct Homewalk Belief/Authority/PostgreSQL writes needed | Architectural boundary implemented for existing routes/local owners; complete reviewed flow not demonstrated. | S2/S3/S5 use Hub canonical owners, read-only resolver and no client SQL/Belief/Authority endpoint. Future Claim/projection integration must preserve this boundary; full Homewalk flow NOT_RUN. |

## Delivery commands, blockers and stale status notes

- Original e_02.sh/e_03.sh/e_04.sh commands exist and route real tests. E-05's
  requested `tests/homewalk_demo/e_05.sh` does not exist at this revision;
  core9 and the named retained-source PG case are instead in their real test
  suites/harness, with exact lane commands recorded in R5. This is a delivery
  command gap, not evidence that its tests were never run.
- RI records both-axis lane review closure. Lane reports still saying fixed
  review “pending” (R4:60–61; R5:184–185,220–221; RM:151–152) should link to RI
  as superseding review history. Full integrated gate remains pending until the
  coordinator's actual receipt; do not preemptively label it PASS.
- R2's earlier “actual model binding still required” paragraph is superseded by
  MB/RM; only staged integration/production qualification remains. R3's opening
  A3 row still calls corruption checks future work, although its later MCAP
  section records them. Refresh the top delta, retain historical evidence.
- R4:164–168 mixes historical absent journal/typed-review inputs with genuinely
  absent mapping integration: journal and local typed-review/source resolution
  now exist, but their identity composition does not. R5 accurately distinguishes
  correlation from validators; do not relabel it qualified validation.
- Campaign README:115–120 should include E-05 among partial slices. Its current
  6aa tuple/model-registration-absent snapshot (:89–99) stays historical until
  the coordinator advances the tested revision and exact hashes after the gate.
- No row is wholly blocked on missing approval: approved Engram creation/
  integration work remains. External Homewalk checkout/Swift/native capture,
  actual calibrated models and qualified scene/clock/frame inputs are unavailable
  here and their required acceptance is NOT_RUN. Source text/profiles cannot
  manufacture those inputs. No canonical/original task or full row is accepted
  by this inventory, and no completion percentage is calculated.
