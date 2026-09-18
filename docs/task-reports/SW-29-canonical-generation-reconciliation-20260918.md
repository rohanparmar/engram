# SW-29 canonical generation reconciliation — 2026-09-18

This bounded SW-29 slice connects the private native generation barrier to
canonical admission of original execution reports. Its source is the campaign
task and INTERFACES sections 6–8. It does not complete supervisor replacement,
fresh provider conversation startup, API restart orchestration, or World restore.

The trusted restart owner must durably BEGIN the native barrier before replacing
canonical authority, then reopen the driver with exactly the next authenticated
generation. `reconcile_generation` checks that generation against current
canonical history and reporting-source admission. It reads the native owner's
complete accepted-ID set, including work omitted from ordinary task scheduling,
and admits the retained, signed original reports through the normal mission
owner. A database failure leaves activation pending. Only a complete current
set of admitted report cursors and hashes is sent to ACTIVATE. Native reports
that change during the sweep require a later exact retry; no automatic new
transition or execution ID is invented. Exact activated retries and a later
canonical replacement retain the existing fences.

Native boot, configuration, run, epoch and timestep bindings are checked for
each reconciliation reply. Terminal cut availability remains enforced by the
native barrier. No command, lease, policy, source trust or verified Outcome is
created. The caller remains responsible for the BEGIN-before-replacement
ordering; this method is a trusted Rust interface, not a model tool or HTTP API.

## Cross-language wire correction

The actual Rust/native test exposed a deterministic protobuf ordering mismatch.
Prost orders a oneof at its lowest possible tag; the new generation reply uses
tag 11 while status uses tag 10. Python emits numeric tag order. A private Rust
encoder handles only this reply alternative and keeps the generated contracts
untouched. Incoming bytes must still exactly match canonical encoding before
HMAC verification. Unknown/duplicate/noncanonical fields remain rejected.
A Python-generated fixture preserves the actual status, fault and large clock
values; the native integration test exercises authenticated messages.

## Observed evidence

The first setup attempt failed because its Unix socket path was 105 bytes. The
test-owned runtime directory name was shortened; product socket and timeout
rules were unchanged. The next attempt reached the actual Rust/native BEGIN
and failed `InvalidReply`. With wire order corrected, the test reached the
unimplemented canonical seam and failed `StaleGeneration`, the behavior RED.

The implemented path passed the actual owned PostgreSQL/native test in 6.92
test seconds (24.273 wrapper seconds). It revokes INSERT permission after
native acceptance, retains the original report, replaces canonical generation,
rejects the old driver, reopens the original journal, refuses activation while
writes fail, then restores permission and activates from admitted history.
The strengthened run also passes, checking exact Database/StaleGeneration
failures, invalid transition bindings and refusal after a second replacement.
Its wrapper took 25.559 seconds. These initial results have working-tree source
snapshots; fixed-source qualification follows below.

Root formatting passed in 9.299 seconds and again in 5.715 seconds after the
additional checks. Strict inspector library/test Clippy passed in 44.896 seconds
before the final test-only additions. Complete logs, source snapshots and owned
database setup/cleanup records are retained under
`tests/swarm/g1/evidence/generation-reconciliation/`. Each public payload passed
the unchanged secret rules before lossless compression. No private native
credential file is included. Required root lint/test and independent Standards
and Spec reviews remain pending on the fixed source.

No provider call, LIVE run, operative policy activation or physical limit change
occurred. Full LIVE acceptance remains 0/3 and held-out acceptance remains 0/5.
The existing exact G1c approval does not authorize a new candidate. The cumulative
1800-second budget is unchanged. This report grants no task-graph DONE status.

## Fixed-source component qualification

Clean `cb3b3b0ed594f98acfd64b510ff72cd148d7efb8` passed the actual
owned PostgreSQL/native reconciliation case: 7.11 test seconds, 19.641 wrapper
seconds. Its 60 captured source files match that commit exactly. The public
archive retains 186 files, including the original report, activation response,
commands, database ownership checks and successful cleanup. Native credentials
and private runtime state are excluded.

On the same fixed source, the Python/Prost ordering regression selected and
passed one Rust test (66.686 wrapper seconds). The authenticated gateway client
suite passed all five tests (0.54 test seconds, 33.105 wrapper seconds). Root
`just fmt` passed in 7.573 seconds and `just lint` passed in 274.361 seconds.
The isolated root `just test` in `eg-gen-qa` remains pending at this evidence
checkpoint; these component and static results do not establish its result.

Three unsuccessful checks remain explicit: the earlier `--exact` wire filter
selected zero tests despite process exit zero; the first client run failed at
import because checkout-root `PYTHONPATH` was missing; and the initial formatter
bootstrap failed with pnpm's ignored esbuild-build error. The pnpm automatic
configuration diff is retained. The corrected runs use the qualified existing
tools and explicit checkout Python paths; no product constraint or dependency
was changed to pass them. Exact commands, source heads, working-tree flags and
elapsed times are in the matching JSON receipts.

Independent Standards and Spec reviews of `38ef76c7...cb3b3b0e` found no blocker
for this bounded component. The appended evidence was secret-scanned before
compression, then all 39 stored/raw hash and length pairs were checked. The
previous failures and working-tree snapshots remain intact. Runtime restart
orchestration, new provider conversations, native World restoration and full
SW-29/demo acceptance remain open; no LIVE call or operative activation occurred.

## Completed original full-root result

The isolated clean `cb3b3b0e` root `just test` finished with exit 101 after
3,661.365 seconds. Its final `homewalk_bounded_manifest` suite reported six
passed, one failed and one explicitly ignored test. The failure was
`actual_bounded_artifact_endpoint_and_receipt_count_keep_legacy_ceiling`, returning
`ReceiptMismatch`; this is the same fixture ordering failure retained in the
other original-source gates. The entire original log and run metadata are
losslessly retained in
`tests/swarm/g1/evidence/generation-reconciliation-root-failure/receipt.json`,
with stored/raw SHA-256 and byte lengths, after secret scanning.

This supersedes the pending status above for that exact run. Its component and
fmt/lint passes remain valid for their recorded scope, but the original full
gate failed. The reviewed fixture correction and owning source-manifest refresh
are integrated into the later combined runtime branch; their combined full gate
is separate and remains pending here. No source, assertion, authority or
acceptance state changed in this evidence-only update.
