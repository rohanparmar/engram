# E-05 capability-revocation insertion exclusion

Assigned base: `16a26fcebb2d76306df01ba4ffd61ac4fd25db01`.
Branch: `task/E-05-controller-revocation-latch`.

This bounded implementation closes the demonstrated direct-writer exclusion
prerequisite. It does **not** implement HUMAN qualification, positive projection,
physical dispatch, or E-05/C-03 acceptance. The coordinator reviewed the exact
trigger SQL before application and approved migration0039 under the user's
campaign approvals. The [RFC](../rfcs/proposed-homewalk-capability-revocation-latch.md)
remains Draft, not a self-accepted protocol decision.

## Implementation and requirement delta

Original E-02 requires server-bound tenant/site/Actor/purpose and revocation
denial; E-05 keeps model-only proposals out of accepted Beliefs. C-03 keeps
policy/Authority independent. Canonical M0-007 requires immutable migration
history and reproducible schema; FR-SEC-001/NFR-SEC-001 require scoped retrieval
and ordinary services under forced RLS. Their original source/task statuses
remain unchanged. This separately assigned prerequisite does not assert that
those entire tasks or physical commit-time reauthorization are accepted.

Migration0039 adds one trigger-only SECURITY INVOKER BEFORE INSERT guard to
`homewalk_capability_revocations`. Before waiting it checks exact current scope,
single purpose and Actor attribution, then resolves the real RLS-visible grant
and its original issuer. It obtains the real token fingerprint and acquires
exactly the canonical signed-big-endian first-eight-byte transaction lock. It
rechecks scope/visible grant after the wait and stamps NEW record time from the
database clock. No new lock domain, public permission helper, role, grant,
policy, source admission, expiry rule or callback is introduced.

Approved direct-writer tightenings: wrong/NULL/hidden/missing/issuer-mismatched
inputs uniformly return value-free42501 before the grant wait; missing parent
formerly reached a23503 FK failure. Caller-supplied NEW recorded_at is replaced
by post-wait DB time. Public profile-bound revoke remains reentrant; exact retry
does not rewrite the original row/time. Already-expired grants remain revocable.
The GUCs remain trusted service context, not SQL-client authentication.

Accepted migrations0001–0038, the generic0037 refusal,0038 Edge latch, Hub runtime
authorization code, original sources, validators and sealed proof archive are
unchanged. Manifest/version metadata advances to39 and `db/schema.sql` is
regenerated through the canonical clean migration harness. No hand-edited schema
or generated EMP binding. Historical CAPTURE revocation remains distinct from
deleting admitted source evidence.

## Observed evidence

The original [test-only proof](E-05-controller-revocation-proof.md) remains intact:
direct SQL formerly committed during native authorization, but the native owner
correctly denied and rolled back at its final check. No unsafe effect commit was
observed. The new desired-exclusion test retains that genuine RED before0039.

| Receipts | Observed result |
| --- | --- |
| 01 | Genuine desired-wait RED: real direct app revocation committed while native controller lock remained held; native final authorization still denied |
| 02,17 | Public revoke baseline/after0039 PASS: actual lock wait, import-first commit, exact retry and later denial |
| 03 | Direct-writer GREEN: actual wait, import-first commit, post-wait DB record time, later authorization denied |
| 04 | Wrong/NULL tenant, site, Actor, purpose, grant, wildcard/multi-purpose and real non-issuer Actor refuse before an observed live native latch |
| 07,16 | Hidden grant/absent context deny; final16 additionally retains the actual grant latch throughout the pre-wait negatives |
| 08 | App trigger-disable, replication, owner/receiver role escalation and immutable-grant/revocation mutation deny; COPY FROM returns0A000; actual invoker/search-path/ACL/trigger catalog checks PASS |
| 09,12 | Real public-issued high-bit controller interoperation PASS; twelve literal SQL/Rust signed-big-endian/sign/suffix vectors PASS |
| 10 | Session unlock/all cannot remove the trigger's transaction latch; actual public revoker waits, savepoint rollback removes pending row/releases latch, then one real revocation commits |
| 11,13 | Supported RR/SERIALIZABLE insertion/retry/rollback and DB-owned timestamps PASS; actual expired public grant remains revocable |
| 18,19 | Historical CAPTURE/current-controller distinction and wrong-purpose42501/exact direct retry PASS |
| 06 | Full clean migration/tamper/security harness PASS; canonical snapshot regenerated, restored into a separate empty database, exact schema and security-catalog parity PASS |
| 14,15 | `just fmt` and `just lint` PASS, including strict workspace/all-target Clippy; established bounded OpenAPI check reports PyYAML unavailable |
| 21 | 276 protected source files, all38 accepted migrations and sealed proof bytes preserved; manifest is an append-only39-entry extension |

Every numbered command has original output, argv/environment, source identity,
timestamps and exit status under `/tmp/engram-controller-latch-evidence.amDecH`.
Development output is not relabeled as a clean combined gate. Receipt05 preserves
a task-local Ruby runner incompatibility before invoking the migration command;
06 is its successful actual execution. Receipt20 preserves an encoding-sensitive
review-script false alarm: both original/source ACCEPTANCE_MATRIX SHA values
were identical; binary comparison21 passes. Neither is a production failure.

## Limitations and handoff

The named PostgreSQL cases each actually execute one ignored integration test in
a fresh disposable database. Filtered declarations are not passing tests. The
high-bit case bounds real randomized public issuance at64 attempts rather than
fabricating a grant or digest. Latches can add contention; opposite multi-grant
orders may deadlock and require whole-transaction retry. This is not a new
automatic retry or stale-snapshot authorization guarantee.

Root owns shared PG registration/manifest/handoff updates, independent two-axis
review, the clean combined `just test` and explicit persistence gate; these are
**NOT_RUN by this lane**. No Homewalk-machine, empirical model, hardware, release
or real deployment acceptance. The future qualified RC owner still needs the
separately reviewed whole-key/NOWAIT closure and app-unforgeable current-use
qualification design;0039 does not provide a reusable permit.

## Fixed checkpoint and sealed archive

Implementation `403be64c50a982be83777bfdad987abe34c2850b` is DCO-signed and
pushed. Clean fixed formatting24 and actual native direct-wait25 both PASS with
unchanged HEAD and empty before/after status. This does not relabel the earlier
development lint/matrix or replace root's clean combined gate.

[Exact evidence archive](../campaigns/persistent-memory/evidence/controller-revocation-latch-403be64.tar.gz):
2,411,231 bytes, SHA-256
`712ce7f7aa9a5082ebbeb6d3a907282ef7bda491196b7c725c279410899fe244`.
All285 files,24 command receipts, original failures,12 fixed Git source files
and12 distinct actually passing PostgreSQL cases were verified. The pre-command
runner failure05 is retained separately, giving25 numbered attempts. Exact
fixed diff SHA-256:
`5e86a5c6c28d47206e30215745fa6e274db42ef7284a593da9eea1fadd2c4862`.
The archive and prior proof archive remain immutable; this evidence-link update
changes no implementation.
