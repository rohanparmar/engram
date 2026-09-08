# E-05 controller-revocation exclusion proof

Assigned base: `7ffcf760200379d0f9858a227030b0c08aa078dc`.
Branch: `task/E-05-controller-revocation-proof`.

This is a separately assigned **test-only prerequisite investigation**, not an
implementation of qualified projection or an E-05 acceptance claim. No runtime,
migration, role, grant, policy, protocol or canonical task status is changed.

## Proven result

An ordinary, correctly scoped `engram_app` INSERT can commit a revocation of a
real public-issued IMPORT/controller grant while an actual native-import
transaction holds that grant's canonical fingerprint lock. The native owner
then correctly observes revocation at its final current-authorization check:
it returns `AccessDenied` and rolls back its import receipts, Claims and
current/history Beliefs. **No unsafe effect commit was observed.**

By contrast, public `HomewalkAdmissionStore::revoke` waits on exactly that
fingerprint lock. The test observes the actual waiting lock and its importing
backend via `pg_locks` and `pg_blocking_pids`; a timer only bounds failures.
After releasing the real DOCUMENT policy pause, import commits `REVIEW_PENDING`,
then public revocation commits. Exact revocation retry retains one row, and
subsequent public authorization and import-metadata access are denied.

All source Events, consent enrollment, native documents and grants come from
the existing real public fixture owners. No fake grant, source admission,
qualification receipt, SQL sidecar or production pause hook was introduced.
Observers and writers connect before pausing the synchronous external policy;
this avoids starving a newly spawned connection driver behind that pause.

## Source of truth and proposed next owner

The original [E-05 task](../campaigns/persistent-memory/sources/DEMO_TASKS.jsonl)
requires reviewed, source-bound qualification and excludes model-only accepted
Beliefs. This bounded proof investigates a prerequisite for a future current-use
owner; it does not satisfy E-05/C-03 dependencies or physical dispatch's
commit-time reauthorization requirements.

`db/migrations/0030_homewalk_capability_admission.sql:47–87`
grants app SELECT/INSERT under forced scope RLS and denies mutable revocation
operations, but has no revocation INSERT lock trigger. The
canonical writer and authorizer (`services/hub/src/homewalk/admission/postgres.rs:548–715`)
both lock the first eight fingerprint bytes as a signed big-endian i64. The
real native owner (`services/hub/src/homewalk/admission/imports.rs:219`)
retains this authorization transaction and performs later current rechecks.
The test does not invoke a private authorization helper or reproduce a token.

Smallest proposed DDL owner, **not implemented or approved by this checkpoint**:
one future additive, trigger-only SECURITY INVOKER `BEFORE INSERT` guard on
`homewalk_capability_revocations`, fixed `pg_catalog` search path and qualified
objects. Validate real visible grant plus exact receiving scope before waiting,
acquire the existing fingerprint key (not a new lock domain), recheck current
scope after waiting, and assign DB record time after the wait. Preserve existing
public revoke retry and historical CAPTURE semantics; add no role/ACL/SELECT
privilege or public reusable permission helper. Match actual operator
attribution without using caller-provided hidden grant facts. Scope and
missing-parent failures must remain value-free. Exact trigger SQL, compatibility,
COPY/direct-INSERT and hostile-role controls require separate root review and
migration allocation; accepted0001–0038 remain unchanged here.

## Exact development checks and limitations

| Receipt | Observed result |
| --- | --- |
| 01 | Test compile failure: selected Event scoping helper is private; switched to existing public Claim transaction scoping, no production export |
| 02 | Test synchronization failure: newly opened observer driver was delayed until the synchronous pause expired; not the requested race RED |
| 03 | Genuine RED: direct app revocation committed while actual fingerprint lock remained held; final native denial/zero effects verified before exclusion assertion failed |
| 04 | Control setup failure: reopened native store before fixture Site/policy setup; corrected fixture ordering only |
| 05 | Public revoke blocking control PASS, exact retry and later access denial |
| 06 | Explicit direct-writer characterization PASS; this is a regression description of a missing prerequisite, not a fixed guard |
| 07 | Other real purpose denied by RLS (42501); original authorization still valid, then exact direct retry inserts1/0 rows and current access denies |
| 08 | `just fmt` PASS |
| 09 | Existing historical-CAPTURE/current-controller test PASS; historical source admission remains readable after append-grant revocation |
| 10 | `just lint` PASS, including strict workspace Clippy/conformance; established OpenAPI bounded fallback reports PyYAML unavailable |
| 11 | Runtime, migrations, contracts, original sources and canonical task graph unchanged from assigned base |
| 12 | Incorrect documentation command path, exit127; not a documentation result |
| 13 | Documentation strict build rejects three links outside docs; changed to exact source path/line citations without changing check strictness |
| 14 | Corrected documentation links/build PASS |

All attempts retain exact command, HEAD/status before and after, timestamps,
environment, output hashes and the test source used for each command. The
original desired-exclusion RED source is retained separately from the final
characterization assertion. The dedicated harness runs one named ignored PG
case per fresh disposable database; unrelated filtered/ignored tests do not
count as passing. Commands05–07 used separate containers; their build cache can
serialize normally. No fixture image override or source trust bypass was used.

Full `just test`, explicit persistence, a clean combined implementation gate,
and paired independent Standards/Spec review are **NOT_RUN by this test-only
lane**; root owns integration/gate/review scheduling. No Homewalk-machine,
hardware, empirical model, qualified projection, migration0039 or deployment
result is claimed. This checkpoint preserves the generic0037 refusal and the
reviewed0038 Edge latch exactly.

[Exact sealed evidence](../campaigns/persistent-memory/evidence/controller-revocation-proof-7ffcf76.tar.gz):
56,466 bytes, SHA256
`a80d0622c041e6a9286aa63e2354744d0a0947903679e711a2c872820746a491`.
All14 command receipts, their exact test-source snapshots and47 extracted files
were verified; source identities include unchanged0030/0037/0038, canonical
authorization/import owners and the original joined fixture. Earlier archives
remain unchanged.
