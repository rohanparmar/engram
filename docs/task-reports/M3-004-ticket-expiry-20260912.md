# M3-004: preserve exact ticket expiry through admission

This bounded correction follows an actual failure in restored hosted root
validation. It does not complete M3-004 or promote any task status.

The cc9 candidate's root job
[103466466987](https://github.com/rohanparmar/engram/actions/runs/34662073029/job/103466466987)
failed after 43m10s. Its actual checkout was
`69704fd85cdcdcc228072b77d62f87c8df85294f`, merging
`cc9aacb2949cb78425f3e512a690831a9090445e` into
`4c434a67f26f92a29d45c78b87ab7e7f858ea780`.
There were 305 selected PostgreSQL starts, 304 exact nonignored passes and 304
successful clone removals. Selection 305,
`evidence_ticket_requires_exact_parent_and_replays_exact_issue`, returned
`IdempotencyConflict` for an identical retry. Final free disk was 5.2G, with
target 2.8G and deps 2.5G; this was neither a timeout nor disk exhaustion.

The installed package's three integration tests and the installed client and
receiver restart cases passed before that failure. The remaining 61 default
selections, separate database restart, projection matrix and later root phases
were not reached. The other four enabled workflows passed on cc9; their logs
do not substitute for full root or required security acceptance.

## Cause and correction

`EvidenceTicketIssue` accepted nanosecond expiry values, while the locked
PostgreSQL driver stores integer microseconds. The adapter then compared the
persisted expiry with the original value exactly. A caller could receive an
accepted ticket that its own identical retry could not match. The existing
sync service derives expiry from UUIDv7 milliseconds; the fixture's wall clock
made this missing internal admission check visible on Linux.

Admission now rejects submicrosecond expiry values and Chrono's leap-second
representations before opening the transaction. The latter also lose their
representation through the locked driver. Exact comparisons remain unchanged;
distinct supplied expiry facts are not normalized into a shared identity.
Representable microseconds finer than milliseconds remain valid.

This adds no current-time check. Exact committed manifests may still replay
their durable ticket after upload expiry; first-seen expiry and the existing
15-minute bound remain governed by the unchanged store/SQL path. Descriptor
`created_at` projection, Event bytes, operation digests, current session checks,
upload authorization, schemas, pins and retention rules are unchanged.

The five direct-store fixture constructors now use an explicit future expiry
with nanoseconds `123_456_000`. The existing replay scenario checks refusal at
one and 999 additional nanoseconds and for a leap representation, with zero
committed tickets. It then checks exact persisted and replayed expiry and a
conflict for a changed, representable one-microsecond expiry. Existing parent,
robot/boot, token, upload and durability assertions remain.

## Observed validation

All three commands used the existing disposable PostgreSQL harness through the
locked tool wrapper, with complete Git-visible source identities retained:

- Diagnostic RED74 fixed the old fixture expiry at `123_456_789` nanoseconds.
  Identical replay failed locally with the hosted error in 19.883151 seconds.
- Regression RED75 expected early refusal. Instead, the old store committed a
  ticket, persisting input `123_456_001` as `123_456_000`; the test failed in
  7.678547 seconds.
- GREEN76 passed all five existing `sync_evidence_postgres` acceptance
  selectors in 22.793660 seconds. Each ran once with zero ignored cases and
  completed the harness's passed-clone removal. No new selector was added.

GREEN76's store and test source SHA-256 values are respectively
`6d9e390e433e77707bea38f716b70760bc05c43aee5709a019240b845f33a12f`
and `d2ae844d2eb35cc54c0a4511863177de79bc0b80c1b2047b8de1483d0bdc1170`.
Its log SHA-256 is
`5711b8ae14404e7a6fdc256540bddc6be1dccd52d6c8392c5e85d4d3e3d16607`.
These are unchanged dirty-source runs over cc9, not hosted successor results.
The exact before/after test bodies and original store are preserved alongside
the receipts in the additive [portable evidence packet](evidence/m3-004-ticket-expiry-20260912/INDEX.json).

The independent Spec diagnosis checked the locked Chrono and PostgreSQL driver
sources against Cargo.lock and found no contract conflict for this admission
guard. Formatting, lint, fixed-source review and full successor root acceptance
follow the narrow proof. No separate persistence run, expired-ticket runtime
rerun, native device proof or full security result is claimed here. The required
`security-supply-chain` context remains absent and blocks merge under the
repository contract, even if successor root validation passes.
