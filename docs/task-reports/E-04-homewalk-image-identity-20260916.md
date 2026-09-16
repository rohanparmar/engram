# E-04 standalone HUMAN image identity

Status: bounded implementation locally validated and independently reviewed; not campaign or physical acceptance.
Base: `0e980467086cf0387c77549b402ba75862753163`.

## Bounded objective and source

The explicit producer-to-memory assignment requires legitimate object and place
IDs for a second capture while preserving the earlier usual-location teaching.
Existing image teaching creates both IDs only while asserting `normal_location`.
This additive identity-only operation closes that prerequisite through the
canonical Entity/alias owners. It does not complete E-04/E-05 or LOOP-B.
FR-ID-001 persistent identity, FR-ID-002 unresolved alternatives and FR-ID-003
compensating merge history remain unchanged. An explicit HUMAN create/select
decision does not fabricate a MODEL distribution or merge/reverse an Entity.
The E-04 campaign task is in
`docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl`; no E-04 entry exists
in the milestone task graph. Its broader continuity, ambiguity and reversal
acceptance remains open under the user's bounded integration reprioritization.
Product Spec sections 4.7 and 8 retain the canonical Entity/alias and unresolved
hypothesis semantics; the approved personal-device applicability remains intact.

## Contract and ownership

`HomewalkHumanImageIdentity` reuses the exact image selector and create/select
intent from image teaching. Descriptor 0023 and independently selected source
registry leave prior registries/receipts unchanged. Receiving/v10 is a separate
closed opt-in over the same approved personal bounded 22ba9d8 installation.
Migration 0046 adds an append-only RLS-protected correlation index; canonical
Entity and sourced NAME aliases remain the owners. There is no Claim, Belief,
spatial relation or model qualification effect. No new dependency or model data.

The source has its own signed HUMAN Event and current REVIEW admission. Consume
requires controller IMPORT and the author's current original REVIEW grant,
checks exact retained source import/hash/RGB and current permissions, writes
atomically, and rechecks after blocking operations. Exact retries reuse IDs.
Reads use MEMORY_READ, current source policy and exact original evidence, with
no normalization or canonical repair. Original clocks/uncertainty are returned.
Evidence bytes use the existing independent MEMORY_READ/EVIDENCE_READ API.
No installed source policy, live database or retention rule is modified by
startup. Existing receiving/v1-v9 and teaching semantics remain unchanged.

## Validation checkpoint

Development receipts are retained locally under
`/Users/rohanparmar/Documents/Codex/engram-validation-20260916/image-identity`.
The raw configured HTTP journey passed identity create, exact retry, actual
PostgreSQL stop/start, cold original-evidence read, unchanged earlier teaching
and revoked-memory refusal. The database migration/snapshot/security harness
passed. Three Rust identity tests plus four teaching regressions passed; 22
focused Python authoring/transport tests passed. `just fmt` passed using the
pinned uv groups. Failed setup/implementation attempts remain labelled as
failures in `checkpoint-notes.md`; none replace successful acceptance.

The isolated installed-wheel journey also passed, using fresh Python processes
for admission, consumption and cold read after actual database restart. Additional
configured refusal checks passed for separate identities sharing one name,
explicit reuse, kind/request/image substitution, revoked REVIEW, absent effects,
corrupt and unavailable original evidence, closed v10 startup and legacy v9
route absence. A missing native document correctly returns typed retryable 503;
corrupt bytes return 403. Receipt 27 failed because the test expected 403 for a
missing file; receipt 29 passes the corrected expectation without a runtime change.
The clean signed `ecf49669ee3d424cecdfdddca1539436c76446d2` checkpoint passed
both post-append grant-expiry cases (IMPORT and the original HUMAN REVIEW).
Each grant was observed valid when the final database append began, then
expired during an instrumented delay in the disposable test database. HTTP
returned 403, no identity was readable and the complete durable table inventory
was unchanged. Production deadlines were not altered. Receipt 37 took 145.839
seconds; the test itself took 90.38 seconds. Earlier probes 31/34/35 failed to
reach the intended barrier before their short grant expired during source
verification; their failures remain retained and are not post-append evidence.

Clean checkpoint formatting passed (receipt 39, 4.402 seconds). Root lint
receipt 40 failed because build metadata still advertised schema 45 after
migration 0046. The canonical metadata and its Rust/Python version assertions
are updated to 46; the narrow static version check passes (receipt 41).
Root lint receipt 44 then exposed that its package test used bare mise Python
without the declared `jsonschema` dependency. The lint entry now selects the
locked conformance/docs uv environment, matching the root test entry. All three
offline package/sdist/isolated-install checks pass through that entry (receipt
46, 4.213 seconds); no dependency or product behavior changed.
Strict documentation checks pass after correcting the handoff anchors and using
an immutable source permalink from this report (receipt 50). Root lint receipt
52 then reached Clippy. Its mechanical findings are repaired without changing
input tags, database error mapping or test assertions. Four ordered integration
fixture/test functions have documented, function-scoped line-count exceptions.
The added receiver state also enlarged nested Inspector startup futures;
boxing the existing shared configured-loader future avoids that growth across
callers while preserving checks, errors and timeouts. Narrow workspace Clippy
passes (receipt 57, 12.802 seconds). The unsuccessful lower-loader boxing probe
is reverted and retained only in diagnostic receipts 55/56.

## Clean runtime validation and consumer pin

The exact clean runtime is `b3a7287210229660d2244c0d3e5e15050831cc9c`, tree
`98fb9db27c283d6c1373c20b8c890bfecb3f607c`. Both independent Standards and Spec
reviews report zero active findings, including the final repair delta. The
initial schema metadata finding is closed. Reports and the separate-axis
aggregate are in `review-ecf49669/` and `review-b3a72872.md` under the local
validation directory above. The delivery documentation changes no runtime code.

All three commands ran from that clean source and verified it was unchanged:

```sh
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just fmt
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just lint
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just test
```

| Gate | Receipt | Seconds | Result |
| --- | --- | --- | --- |
| Format | `59-root-fmt-b3a72872.json` | 4.317 | PASS |
| Lint | `60-root-lint-b3a72872.json` | 72.016 | PASS |
| Test | `62-root-test-b3a72872.json` | 3927.936 | PASS |

The exact environment is retained beside each receipt in its `-config.json`.
It supplies the original 3def/29ff, b830 and bounded 22ba9d8 input paths and the
SHA-256-pinned frozen receiver; none of those configured groups was skipped.
One owned optimized Cargo target, two build jobs and the locked uv groups were
used. `gates-b3a72872-summary.json` independently records terminal results and
log hashes. The root test log SHA-256 is
`01eff4da99dff84a64a8c2596a8f5a25defc0257451b576c4b1943709b99376b`.

Root test passed 454 selected site-ledger cases, the 35 fresh-database
projection-guard cases, cross-language golden conformance and 256 fixed-seed
property cases. All three new identity cases ran: installed public SDK and
actual database restart (54.62 seconds), substitution/revocation/post-append
expiry refusal (90.06 seconds), and explicit-v10/legacy-v9 route closure.
`62-identity-cases-b3a72872.log` retains their exact excerpts. Earlier teaching
and correction/history restart cases also passed on all selected producer
profiles. No generic projection guard or qualification UNKNOWN was removed.

The complete skipped-registration audit is `62-coverage-inventory.json`.
Of 654 ignored Rust registrations in the workspace stage, 504 had executed
successfully earlier in this same root run. Another 137 are shared-source
Inspector fixture registrations not separately invoked; their canonical Hub
registrations passed. Ten omitted legacy original-input tests then passed on
the same clean, unchanged source in receipts 63/64 (4.214/5.966 seconds):

```sh
./scripts/mise.sh exec -- cargo test --locked -p engram-core --test homewalk_personal_access --test homewalk_personal_manifest_validation --test homewalk_personal_material -- --ignored
./scripts/mise.sh exec -- cargo test --locked -p engram-hub --test homewalk_personal_app_source_material -- --ignored
```

Remaining opt-in cases are explicitly NOT_RUN in this validation:

- `pinned_original_example_allows_same_byte_input_path_collision`: the separate
  upstream-example input was not selected; no upstream example is vendored.
- `personal_bounded_original_teaching_reopens_after_receiver_restart`: the
  separate receiver-only/conversational selector was not selected. The stronger
  database-restart case passed here; prior conversational evidence at `c2001dec`
  is recorded separately and is not relabelled as this source's execution.
- `projected_mcap_is_accepted_by_configured_rerun_cli`: the official Rerun
  executable opt-in was not configured.
- `tests/persistent_demo.py::PersistentProfileTests.test_real_services_restart_without_replacing_owned_state`:
  `ENGRAM_PERSISTENT_DEMO_INTEGRATION=1` was not selected; Docker was available.

Receipt 61 built the private SDK offline from clean `b3a72872`, with verified
`source_dirty: false`. `package-b3a72872-identities.json` records local paths:

| Artifact | Bytes | SHA-256 |
| --- | --- | --- |
| `engram_native_import_client-0.1.0.dev0-py3-none-any.whl` | 195914 | `5dc2f8258729145d47a3568e0ccbdeca5587fc497ca9fd1b8559d242f985c7cf` |
| `engram_native_import_client-0.1.0.dev0.tar.gz` | 147125 | `1f381504e4f3ded8fcaff5b90cb3d46073ec3a9dff48df7c1eb34ed786263f5d` |

[PR250](https://github.com/rohanparmar/engram/pull/250) publishes the executable
consumer handoff and exact supported source/package combination. Actions remains
disabled by user request. `62-docker-after.json` verifies no containers and the
exact original 90 volumes, with none added or missing. Private producer inputs
and the frozen receiver are retained; test cleanup is ownership-scoped.

## Acceptance boundary and handoff

The [shared consumer handoff](https://github.com/rohanparmar/engram/blob/b3a7287210229660d2244c0d3e5e15050831cc9c/specs/homewalk-demo/v1/native-import-client.md#standalone-human-image-identities)
contains schemas, correlation, public calls and provisioning requirements.
The exact producer/validator pair remains 22ba9d8/ba715806. Current test HUMAN
actors and decisions are synthetic over retained producer-authored synthetic
originals; they are not an attended iPhone session or actual user teaching.
Source uncertainty remains unbounded. Positive measurement/model qualification,
qualified observation storage/read composition, second physical capture,
lookalike correction/reversal integration and the Homewalk-owned joint runner
remain open. Supplying reports alone will not implement those missing owners.
