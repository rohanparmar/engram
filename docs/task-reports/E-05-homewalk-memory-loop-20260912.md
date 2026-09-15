# E-05 Homewalk memory integration

Status: in progress; user-assigned integration, not campaign acceptance.
Base: `4c434a67f26f92a29d45c78b87ab7e7f858ea780`. Initial checkout clean; fetched
remote main matches. Open PR221 at `c3a9a8e` owns hosted validation repairs; its
branch/worktree is preserved and not folded into this integration.

The shared executable handoff and acceptance cases live in the existing
[native import client contract](https://github.com/rohanparmar/engram/blob/main/specs/homewalk-demo/v1/native-import-client.md#homewalk-memory-loop).
Homewalk coordination source `f4dee5c` is acknowledged. No producer return fixture
or cross-repository runner result is available in the inspected handoffs.

Agreed test seam: user-requested public configured receiver and fresh authorized
client. Compose existing canonical identity, Claim, source/evidence and current
consent owners. PROPOSED teaching remains human attribution; observations need
their own source/measurement qualification. No forced Belief promotion.

Initial evidence: clean worktree, fetched heads, open PR inventory, Homewalk
handoff/PR65, and source inspection of receiver/qualification/teaching/read owners.
Documentation checkpoint has no implementation acceptance. Required gates remain
narrow seam tests, `just fmt`, `just lint`, `just test`, restart/authorization
acceptance and independent fixed-point review. Joint cases remain NOT_RUN.

Initial compatibility/safety/provenance: documentation only; no contract, generated
binding, policy, consent, migration, physical dispatch, model promotion, dependency
or capture redistribution change.

## Implemented interface slice

The explicit configured SERVICE mapping writer reuses the canonical identity
configuration validators and existing native SUBJECT/OBJECT owner. Private
descriptor/key pins are mandatory; no registration, source policy or consent is
created at startup. Keyless Inspector configuration remains keyless and uses its
existing-only MCAP catalog.

The public Hub POST consumes an existing import and separately admitted signed
HUMAN assertion through the existing canonical Claim owner. The public Inspector
GET reads the exact stored Claim and complete DERIVED_FROM edges while original
files, identity, source policy, MemoryRead and consent remain current. It cannot
create a missing Claim or repair missing canonical rows. The original immutable
transformation artifact is unchanged. A fresh Node SDK/CLI consumer preserves
PROPOSED/HUMAN attribution, exact times, prior bits and evidence selections;
revocation returns no cached answer.

Synthetic fixture evidence through actual owners (not Homewalk producer acceptance):

| Command (`bash tests/site-ledger/postgres.sh SELECTOR`) | Observed result |
| --- | --- |
| `native_mapping::human_teaching_claims::http::native_human_teaching_public_append_preserves_attribution_and_exact_retry` | RED missing route 404; GREEN 1 passed, 3.49 s |
| `native_startup::memory::configured_native_receiver_creates_mapping_and_human_teaching_after_restart` | RED zero mappings; GREEN 1 passed, 5.91 s; actual Hub process restart and exact POST retry |
| `inspector::world_tests::native::native_teaching::inspector_native_teaching_reads_canonical_human_claim_with_current_access` | RED missing GET/CLI; final GREEN 1 passed, 6.82 s; actual PostgreSQL, keyless loader, HTTP and fresh Node process |
| `native_startup::memory::configured_native_writer_rejects_unpinned_keys_scope_and_implicit_dependencies` | 1 passed, 3.08 s; private keys/pins, closed fields, scope, explicit dependencies |

`./scripts/mise.sh exec -- node --test sdk/typescript/native-source/tests/*.test.mjs`:
32 passed, 0 failed/skipped, 40.81 s. Teaching SDK first failed because the
operation was absent. OpenAPI teaching validation passed 2 positive/8 negative
examples; the writer schema's closed-field and bounds test passed.

The read scenario also checks missing Claim, corrupt evidence (403), missing
evidence (503), actual grant revocation (403), separate fresh reader, and signed
consent withdrawal (403). Full canonical/import row inventories prove successful
and refused reads write no memory state. Consent-read operational audit rows are
excluded by the existing oracle; actual withdrawal is sampled separately.

Intermediate attempts retained in `/tmp/engram-memory-*.log`: a writer extraction
compile error (`config` versus `self`), missing `IntoFuture` test import, a test
expecting 403 for unavailable evidence (correct owner result 503), and serde's
distinction between JSON `0` and `0.0` were corrected. Exact prior bits accompany
the numeric value to preserve signed zero through JSON consumers.

Required combined gates and fixed-point independent review are pending at this
checkpoint. Initial `just fmt` exited 127 because the installed pinned
`clang-format` was outside PATH. Initial `just lint` reached documentation checks
and failed the handoff heading anchor; the shared entry now has an explicit ID.
The second lint attempt reached the strict documentation build and refused the
new task report's link outside the published docs tree; the standard repository
URL fixes that warning. `./scripts/mise.sh exec -- uv run --frozen --group ci just fmt`
and `./scripts/mise.sh exec -- ./scripts/docs.sh build` then passed.
The focused all-target Hub/Inspector clippy check passed with `-D warnings` after
correcting a doc backtick, keeping the ordered transaction's explicit length
rationale, and boxing the enlarged Hub startup future. Full `just lint` and
`just test` remain pending; these focused checks are not replacements.

### Fixed-point review and integrity follow-up

Both reviewers inspected `git diff 4c434a6...d02f602` independently. The full
root lint at clean `d02f602` subsequently passed (`/tmp/engram-memory-lint-3.log`).
The required full test gate is still pending.

#### Standards

Two findings: P2 missing public-read refusal coverage for damaged canonical Claim
content and incomplete/substituted DERIVED_FROM lineage; P3 the linked draft RFC
still described the original owner-only checkpoint as making no route changes.
No other trust-boundary, generated-code, DCO or baseline-smell finding was reported.

The follow-up extends the actual public GET scenario with altered prior, substituted
edge kind and missing edge cases. Each checks the entire value-free refusal,
`no-store`, unchanged damaged row inventory, and successful exact read after the
test administrator restores its own baseline. The first run failed: the existing
lineage decoder translated malformed canonical content into retryable storage
failure (503). It now uses the existing Claim error mapping: malformed content is
a conflict, database errors remain unavailable. The rerun passed 1 test, 0 failures,
0 ignored, 325 filtered, 11.58 s (`/tmp/engram-memory-integrity-review-2.log`);
the initial failure is retained in `/tmp/engram-memory-integrity-review.log`.
The RFC now distinguishes the historical checkpoint from the additive public slice.

#### Spec

No blocking defect was reported for this bounded usable subset. The reviewer
separately retained the overall goal's missing imported PLACE/raw evidence,
positive observation/history/identity lifecycle, operator provisioning and joint
cold-restart acceptance. These remain required work, not accepted exceptions.

Review totals at `d02f602`: Standards 2 (worst P2 evidence gap), Spec 0 blocking
slice findings. Follow-up review and final gates on the corrected source remain
pending; the full integration goal remains active.

Both follow-up reviewers inspected `d02f602...d95a298` and reported 0 unresolved
Standards and 0 new Spec findings. Formatting and corrected-source root lint
passed (`/tmp/engram-memory-fmt-4.log`, `/tmp/engram-memory-lint-4.log`). Full root
test at clean `d95a298` stopped in the 139-test Homewalk Python group: the contract
manifest still held the previous teaching OpenAPI hash. No later root gate is
claimed from that attempt (`/tmp/engram-memory-test-d95a298.log`). Added the new
interface files to the existing manifest generator and regenerated its exact file
hashes; no immutable historical artifact or generated binding was hand-edited.
The complete root test must run again on the corrected clean source.

Compatibility/security: additive local draft HTTP/read/startup schema and SDK
operations only. No generated bindings, canonical migration, immutable Claim
artifact, registered source schema, model promotion, source-policy bundle,
consent rule or physical dispatch changed. Caller capability and HUMAN source
attribution remain separate. Generic projection guards remain unchanged.

## Remaining objective and acceptance

### Terminal receiver-slice gate receipt

At clean, unchanged `6f6406b9b90286327224bf0d952daf43e3114b57`, all required
root gates passed. Final `just fmt` and `just lint` receipts are
`/tmp/engram-memory-fmt-5.log` and `/tmp/engram-memory-lint-5.log`.
The terminal full test command was:

```sh
PYTHONDONTWRITEBYTECODE=1 \
ENGRAM_NATIVE_IMPORT_WHEELHOUSE=/tmp/engram-memory-wheelhouse-20260912 \
./scripts/mise.sh exec -- uv run --frozen --group ci just test
```

It exited zero and printed `Foundation test gate completed.` in
`/tmp/engram-memory-test-6f6406b-no-bytecode.log`. The run executed 371 selected
PostgreSQL acceptance cases, the owned database restart and projection guards,
package/generated-contract checks, full workspace conformance, Node typechecking,
and the 256-case seeded property smoke, whose verify/require-pass receipts are
PASS. Conditional ignored cases remain labeled in their suite output; this is
the repository's complete required gate, not a claim of real-device coverage.

Earlier attempts at this pin stopped on an unavailable offline protobuf wheel
and untracked generated Python bytecode. The exact required wheel was retained
in the task-local wheelhouse (protobuf 7.36.1, 456046 bytes, SHA-256
`3cf2ee25d006cee57294a1196ea43b37feb78e0dcd1e8af5c1aeddb777655aca`).
The six generated bytecode files were moved, not deleted, to
`/tmp/engram-memory-generated-pycache-20260912-6f6406b`. Disabling bytecode output
allowed the unchanged generated-tree check to run; no gate or source invariant
was disabled. Both independent reviewers reported zero unresolved findings on
the final interface/integrity/manifest follow-ups.

Subsequent work is explicitly separate: stream binding and test-harness repairs
are PR223; the public operator subset is PR224. Actual aa9 producer archives have
been independently byte-checked, but this tested pin still uses the original fceb
source profile. These later findings do not retroactively establish producer
adoption, native binary execution, physical capture or either memory loop.

### Joint acceptance still required

LOOP-A and LOOP-B remain NOT_RUN on actual producer inputs. PLACE mapping still
requires implementation; current teaching supports an existing active canonical
PLACE and original CONFIRM_NEW OBJECT mapping. SAME, ambiguity/correction/reversal
history, qualified observation composition, combined object history query, raw
evidence retrieval, supported operator provisioning and the joint producer runner
remain unfinished. A Hub process restart here is not the required real producer
teaching/database cold restart acceptance. All shared joint cases remain NOT_RUN.
