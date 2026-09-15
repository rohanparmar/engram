# E-05: Personal HUMAN image-teaching correction

Status: implementation in progress. Branch
`task/E-05-homewalk-teaching-correction-20260914`, base
`b5ed08630d22d9a1a474b78dd124a94dca8e74de`. The clean existing fresh-agent
checkout was reused after its original branch was committed and pushed at
743c90a5; six worktrees remain. The separate personal checkout completed its clean b5ed0863 full-root gate
and published terminal documentation merge 2c51a8bf; its runtime is unchanged.

The user-assigned Engram integration objective and recorded campaign/personal
approvals govern this bounded slice. M2-008 and dependencies M2-002/M2-003/M2-006
remain TODO; this does not claim accepted-Belief projection or milestone
completion. FR-CLM-003's immutable correction history and the existing Claim,
lineage, image evidence, source-policy and capability owners remain required.
The exact local semantic candidate is
[the image-correction RFC](../rfcs/proposed-homewalk-image-correction.md).

## Scope and source findings

The original HUMAN author can correct a `normal_location` testimony to a
different existing ACTIVE PLACE, keeping the same OBJECT, exact Scope and
explicitly confirmed original world-valid interval. A new signed confidence,
including zero, replaces no historical value. The intended owner appends HUMAN
PROPOSED Claim/CORRECTS/DERIVED_FROM/audit atomically and retains original
history. Withdrawal, wrong-OBJECT association, identity merge/reversal,
accepted-Belief projection and qualified physical observations remain separate.

Source audits at frozen b5ed0863 are retained in
`/tmp/engram-personal-correction-next-slice-b5ed0863-20260914.md` and
`/tmp/engram-image-correction-compatibility-b5ed0863-20260914.md`.
The old correction owner is strictly owned_by and copies the old confidence;
its canonical Authority receipt cannot be fabricated from a Homewalk grant.
The local-image audit therefore needs an explicit branch preserving old guards.

Receiving configuration has a separate identity from the source scope
fingerprint. The new history route can retain old index identities, but old
binaries have no runtime schema-version fence. The proposed selective RLS
read fence must serialize with correction commits, including old in-flight
readers, and raise rather than silently omit protected history.

The source-policy snapshot is append-once. New correction Events must already
be permitted for the original HUMAN; this slice will refuse missing permission
without policy changes, reseeding or an alias to an old Event type. This
prerequisite can be explicitly provisioned before an original teaching. Policy
evolution for previously installed policies without it remains unavailable.

## Signed-input tracer

The agreed test seams are the new closed signed Event payload and the existing
configured public source/correction/history/evidence interfaces. The additive
`HomewalkHumanImageCorrection` reuses `CorrectionAssertion`, `Scope` and
`TimeInterval`, with explicit original import/request SHA, image assertion,
target Claim, confidence and reason. All bindings were regenerated from the
canonical Protobuf source. Descriptor 0022 retains the new additive draft
contract; no stable protocol release is implied.

The exact descriptor SHA256 is
`74bd026b2ce85120c5167633f2b7dd0dfdb384bee45280a262dec90aafa431ca`,
source-tree SHA256
`f31dc5919f9e3aa8e001ed57440a9186635957db3351577c922cbca7df1a422e`.
Existing descriptor rows/bytes and image-teaching validator identity stay
unchanged. The new validator remains independently selected and grants no
source-policy permission.

Python's public signer first fails with `UNREGISTERED_SCHEMA` (one test,
0.004 seconds; `/tmp/engram-image-correction-authoring-red-20260914.log`).
After the closed decoder/registration, the signer round-trip passes in
0.006 seconds, preserving exact intent, nanosecond validity and signed zero.
The four-case complete authoring suite passes in 0.009 seconds, including
missing intent, invalid priors, changed predicates, untyped PLACE, invalid time,
unbounded rationale and unknown/duplicate/oversized wire:
`/tmp/engram-image-correction-authoring-complete-20260914.log`.

The Rust public decoder test first fails to compile because the new module is
absent (`/tmp/engram-image-correction-core-red-20260914.log`), then passes.
The completed four new and four original image-teaching decoder tests pass
after a 2.53-second build, each test binary reporting 0.00 seconds:
`/tmp/engram-image-correction-core-complete-20260914.log`.
These are schema/signing checks, not configured receiver, source authorization,
canonical correction, restart, conversational or joint acceptance.

The public correction-admission tracer first fails compilation with the missing
`ImageCorrectionAdmissionStore`
(`/tmp/engram-image-correction-admission-red-20260914.log`). The new independently
selected wrapper reuses the existing current capability and exact signed-source
transaction, including nested Scope, role, source-policy, conflict and final
expiry checks. Its test binary now compiles
(`/tmp/engram-image-correction-admission-build-20260914.log`); the PostgreSQL
test itself has not yet run. This is not source-admission execution evidence.

Root fmt passes. Protobuf descriptor policy/binding and Buf FILE compatibility
against fixed b5ed0863 pass, with logs
`/tmp/engram-image-correction-proto-build-20260914.log` and
`/tmp/engram-image-correction-proto-breaking-20260914.log`. The canonical C-02
generator refreshes and verifies 653 file identities. Full protocol checks,
root lint/test and runtime acceptance remain pending.

The first durable root lint exits 101 in 83.823 seconds with stable before/after
working-source SHA256
`6c576d3e5ad8cb20e60a26f5e47b48baa512d63e2d5ceca614c025fa42b2b998`:
`/tmp/engram-durable-gates-20260913/image-correction-draft-lint-20260914.json`,
log SHA256 `6bfabc3c42bcf69f90187abc3e9c2f293813ac2e4ad87a2ffb69c8bf3fd926d6`.
Clippy requires nesting the new EntityValue alternative with the existing
equivalent patterns. The narrowed retry then identifies the test's empty
String construction. Both mechanical fixes preserve the wire checks. Clippy
for all core/Hub targets subsequently passes in 56.06 seconds:
`/tmp/engram-image-correction-clippy-retry-20260914.log`. The corrected root lint
is still required; the failed receipt remains retained.

## Verification remaining at the source-admission checkpoint

Atomic correction and history/read fence implementation, adversarial admission,
runtime and SQL concurrency tests, complete generated compatibility checks,
root test, independent Standards/Spec review and the final executable handoff
remain required. No correction endpoint or successful canonical correction
journey is published by this checkpoint.

## Executed admission and corrected lint receipts

Corrected root fmt passes in 6.178 seconds. The full root lint then passes in
189.130 seconds with identical before/after working-source SHA256
`48f10c45a1e42e3c78bd2a838f76aaf665faba3a9808c15ea18ea4a6e35710d9`:
`/tmp/engram-durable-gates-20260913/image-correction-draft-lint-retry-20260914.json`,
log SHA256 `946161b474aec01e48beb45d0337ff6a749121a96a8c4e9bb7e17b6d0dc49b83`.
Package integration is explicitly disabled in this lint environment; this
result is not package qualification or full root test evidence.

After the separate frozen personal full run completes all its PostgreSQL and
projection phases, the new admission case and original image-admission control
run through `bash tests/site-ledger/postgres.sh` with exact selectors
`image_teaching_cases::image_correction_source_uses_explicit_policy_and_current_review`
and `image_teaching_cases::image_teaching_source_preserves_exact_human_intent_and_retry`.
Both pass in 31.646 seconds total, using the same unchanged working-source
identity as lint. Receipt:
`/tmp/engram-durable-gates-20260913/image-correction-source-admission-20260914.json`;
log SHA256 `722e2094e9c5a3487f784be83c90f7e74905f71a0615ddc7498a906ec34ba70b`.
The new case demonstrates explicit schema selection, an already permitted new
Event type, exact admission/reopen/retry, refusal after current REVIEW
revocation, and no Claim/alias/correction-audit effects. Original image
admission remains closed to the correction schema and passes its positive
control. This is synthetic authority/source admission, not a canonical
correction or physical/joint result.

The parent recorded the newly created container's exact ID, creation time and
sole anonymous PostgreSQL mount. After terminal success it verified container
absence and that the exact local anonymous volume had no container references,
removed it without force and verified absence. The bounded cleanup receipt is
`/tmp/engram-image-correction-source-cleanup-20260914.json`; unrelated resources
were untouched. No overlapping heavy database test ran.

## Source-admission checkpoint before canonical composition

The schema/signing and current source-admission implementation is checkpointed
before extending the configured correction journey. This checkpoint has no
correction consumption or history endpoint and is not a completed correction
slice. The exact source-admission and corrected root lint receipts above apply;
full-root, independent review and canonical/public/restart acceptance remain
required after the complete slice. The separate personal branch's full test
passes at clean b5ed0863; its documentation merge 2c51a8bf changes no runtime or
test bytes. The current branch does not reuse that result for its new behavior.

## Canonical correction, history and installed client composition

The working implementation now consumes the retained signed correction through
the configured personal receiver. One READ COMMITTED transaction reopens the
original import, HUMAN assertion, image index, normalized evidence and ACTIVE
endpoints, then appends a HUMAN PROPOSED Claim, CORRECTS, original DERIVED_FROM
and typed audit. It locks/rechecks current HUMAN REVIEW and controller IMPORT,
keeps all canonical Authority fields absent, and returns the original effect
IDs on exact retry, including after a later correction. A signed correction
can reverse an earlier place correction while preserving both historical
Claims and their independently confirmed priors. This is not identity reversal.

Receiving/v7 explicitly selects correction admission/consumption and complete
history. Migration 0045 preserves the original owned_by audit guard and adds a
disjoint local-image branch, exact-scope shared/exclusive history latch and
selective old-reader fence. Current history reconstruction checks the full
bounded audited Claim/incident-edge chain and exact signed original/source
correlation. Unknown SELECT policies on audit, Claims or lineage refuse with
no protected result. Independent MemoryRead/EvidenceRead remain current checks;
revoking write permission does not erase authorized historical testimony.

The SDK and installed CLI add explicit personal-history-query and
personal-history-evidence. The evidence command freshly reads history,
metadata and original MCAP, publishing only after all three succeed. The
package builder now includes both correction source and client modules. The
first installed test exposed their omission with ModuleNotFoundError; the
builder's canonical module inventory was corrected before the successful retry.
No PYTHONPATH workaround or copied installed package was used.

### Observed configured and compatibility evidence

Receipts are under `/tmp/engram-durable-gates-20260913/`; each JSON records the
command, working-source identity, time, child exit and log SHA256. All successful
read-only gates below retained identical before/after working-source identities.

| Receipt stem | Observed result |
| --- | --- |
| `image-correction-installed-client-retry-20260914` | PASS, 66.238 s. Installed wheel/CLI, original plus correction after cold Hub, exact retry, original fingerprints, zero prior, two-correction history, stale-target and hidden-policy refusal, independent read revocations with empty stdout/no file. |
| `image-correction-database-restart-20260914` | PASS, 70.843 s. Same journey after an actual owned PostgreSQL restart; test asserts changed postmaster time, unchanged cluster/database, observed outage and readiness. Owned container/volume removed. |
| `image-correction-history-contract-sdk-retry-20260914` | PASS, seven SDK/CLI/closed-schema cases. Includes fresh denial, exact signing/write contracts, forged chain/author/time/prior/evidence refusal and all-or-nothing evidence publication. |
| `image-correction-frozen-concurrency-20260914` | First/read-first case PASS, 63.19 s test time. Second case reached expected correction-first 503 but failed because the test decoded the protobuf failure as JSON. Whole invocation FAIL, 118.760 s; not a passing gate. |
| `image-correction-frozen-concurrency-retry-20260914` | PASS, 94.579 s on the earlier RLS candidate. Correct protobuf refusal decoder; controlled correction-first schedule, receiving/v6 originals upgraded without reseeding, installed client history/evidence, and six validly signed wrong-axis/unchanged-place refusals with no canonical effects. Did not cover the unrelated-name regression found below. |

The frozen previous receiver was built from clean 2c51a8bf, whose runtime is
identical to b5ed0863, and copied before the test. Build receipt
`image-correction-frozen-baseline-build-20260914.json` passes in 11.168 s.
The 73,295,344-byte executable SHA256 is
`69e39c4d59f53697d7e68274082fe2cac6aa9545ce37e247ed34649751e0168f`;
its source/build/copy identity is retained in
`/tmp/engram-image-correction-baseline-2c51a8bf-20260914/identity.json`.
Both schedules use two actual receiver processes and observed PostgreSQL
blocking relationships, not timing-only sleeps or a simulated old decoder.
The old reader returns original testimony before correction, refuses corrected
history afterward and still reads the separate uncorrected object.

The original selected MCAP remains exactly 63,687 bytes, SHA256
`2f369282fbbca53ee69e397408d3fa38cd9eb4e5883e72d3e4a92b77b5f77b26`.
Producer/validator pins and original capture inputs remain those of the approved
personal profile. Local HUMAN decisions, credentials and scope provisioning are
synthetic test authority; this is not a new phone interaction, empirical
observation qualification, fresh-conversation correction proof or joint acceptance.

Canonical `scripts/db.sh up`, `health`, `snapshot --write` and `snapshot --check`
all pass on a separately owned empty database. The generated snapshot SHA256 is
`551c626214e2e090356ea0276c0efec922c23046dbd5ddb63f1076820d2a68df`;
receipt `/tmp/engram-image-correction-schema-20260914.json` records exact commands
and graceful owned-resource cleanup. The private fixtures were not used as the
canonical schema source. All anonymous volumes retained by the narrow harness
were checked for exact ownership/no references and removed without force.

The first standalone SDK invocation omitted managed Python dependencies and
failed importing protobuf; rerunning within frozen uv dependencies passes.
The first fmt invocation likewise lacked the managed clang-format executable;
the full pinned ci/docs/conformance environment passes fmt in 4.538 s. These
environment failures are retained; neither established a product regression.

### Still required for this candidate and the full objective

The new HTTP/JSON and receiving contracts, SDK module inventory, migration
metadata/snapshot and C-02 provenance manifest are present. Root lint/test,
remaining authorization/rollback checks, independent fixed-HEAD
Standards/Spec review, final immutable package identities and the executable
consumer handoff remain required. Source-policy evolution, withdrawal,
wrong-OBJECT compensation, ACTIVE identity merge/reversal, qualified LOOP-B,
correction-aware fresh conversation and Homewalk-owned joint acceptance remain
open under the original objective. This report does not mark M2-008, the
correction slice or the overall integration complete.

The installed correction-write lost-response journey also passes in 81.797 s
(`image-correction-installed-lost-response-20260914.json`, log SHA256
`cdb062f225402f09f37ec3ef3972231f9ff48bf1d0aaa08e80a6e9a4f5318378`).
The transport forwards the real public POST, captures its committed receipt
and deliberately drops the response body. The first fresh installed SDK process
returns an unknown outcome with empty stdout and no automatic retry. A second
process uses only the original signed operation IDs and retrieves exactly the
undelivered receipt; later counts and history prove no duplicate correction.

The existing per-run conversational host now accepts an explicit trusted
`memory_contract: IMAGE_HISTORY` only with `source_contract: PERSONAL`.
A failing history-mode host test precedes the implementation; all six host
tests then pass. The correction fixture can opt into the existing authorized
and revoked checkpoints after another cold Hub restart with both corrections
retained. Both three-minute windows require unexpired read grants and unchanged
canonical inventories. No opt-in creates no host or barrier. Actual model
execution remains pending, and completion nonces alone will not establish it.


### Unrelated name lookup regression and selected-history fix

The earlier RLS candidate passed an unrelated OBJECT-ID lookup but incorrectly
returned HTTP503 for the same uncorrected object's name. The configured frozen
receiver regression failed in 55.540 s
(`image-correction-frozen-name-selector-20260914.json`, log SHA256
`651b2ebb1686fd8007af58950f24ee4a349c57b997c663887e5826c8fcff9525`).
The root-specific protocol exception ran inside the image-index SELECT policy,
which PostgreSQL can evaluate before the caller's name predicate.

Migration 0045 now retains complete visibility checks and the shared history
latch in RLS, but checks protocol support only for selected assertion IDs in the
new reader. The previous binary already rejects incident CORRECTS lineage; its
subsequent READ COMMITTED read observes a committed correction after waiting on
the latch. It returns DIGEST_CONFLICT/409. The new receiver's old-protocol read
returns UNSUPPORTED_CONTRACT/400. Neither silently filters corrected history.

The regression now passes in 106.280 s
(`image-correction-selected-history-20260914.json`, log SHA256
`ce303de4f4beb61422d411a722e122f1d530c40db56fbbf24ad326c041820d10`).
Its working-source digest is stable before/after:
`aca0b70c23f459bea5365bdfb30a1db403d5d140c74859ec068d5f8cd974054a`.
The actual correction-first lock schedule observes POST200 then old GET409.
Both frozen and current receivers read the separate uncorrected object by name
and ID, and refuse the corrected object by both selectors. The same journey
passes installed history/evidence reads after cold Hub restart, exact retries,
original Claim hash preservation, two-correction history, stale-target and
hidden-policy refusals, and independent read revocations. This supersedes the
earlier candidate's HTTP503 compatibility behavior and narrower ID-only proof.

The canonical database up, health, snapshot write/check commands pass again on
an empty owned database, with generated snapshot SHA256
`bbd80e7a9abc0d298e95c188b7a0cae44b043b479bea322e7d745fdd5ce94c48`
(`/tmp/engram-image-correction-selected-schema-20260914.json`). Its exact owned
container and labeled volume were removed. Root fmt passes in 5.315 s
(`image-correction-selected-fmt-20260914.json`). Opposite-order, database restart,
root lint/test, remaining authorization/rollback, fresh conversation and review
checks still need current-candidate evidence.


The opposite actual frozen-reader lock order also passes in 100.671 s
(`image-correction-selected-read-first-20260914.json`, log SHA256
`92f2a2758c661b0e135499594b86f935b233391f746953c337670314e7f1969e`).
The original read completes with HTTP200 before correction commits; subsequent
old reads refuse corrected history while the unrelated object's name and ID
remain readable. The complete configured journey and original evidence checks
pass. Its exact owned container was absent and its captured anonymous volume
was unreferenced, then removed without force.

Root lint now passes in 117.237 s
(`image-correction-selected-lint-20260914.json`, log SHA256
`a1fad3fa25a77628737c28730a110d8c02a5b186afe9755b97cb923fc7ca3e27`).
Both gates retain the same working-source digest before and after:
`cd4cb76c45c071b576261fd017c4672dd7c3fd83d5647d1d4a4113b547b3cb8a`.
This closes the earlier composition clippy failures. Full root testing,
current-candidate database-process restart, remaining authorization/rollback
cases, independent review and actual fresh history consumer proof remain open
at this implementation checkpoint.

## Published runtime and acceptance follow-up

Runtime commit `b92435fdc490090ca19da542d25f46f4ae3ec724` is DCO-signed,
pushed and published as draft [PR244](https://github.com/rohanparmar/engram/pull/244).
The following follow-up adds configured authorization tests and evidence;
production runtime, contracts, schema and SDK sources remain at that commit.
The public seam is the configured correction POST, operator grant issue/revoke,
and current public history read. SQL is used only to observe/control real lock
ordering, inject a post-append failure and check for orphan canonical effects.

### Independent authorization and failure recovery

The new configured case
`personal_image_correction_rechecks_controller_and_rolls_back_failed_append`
is explicitly included in the root private-input suite and PostgreSQL selector
inventory. For each of controller IMPORT and retained HUMAN REVIEW it:

- Issues a legitimate independent grant through the public local operator.
  The REVIEW case admits a new signed correction with that grant while keeping
  the normal controller grant valid.
- Holds the actual grant lock, observes public revocation queue first and the
  correction consumer queue behind it, then releases the lock. Revocation wins;
  both the waiting consumer and a subsequent attempt return HTTP403.
- Holds the actual OBJECT row lock, proves the issued grant is valid when the
  consumer blocks, observes database-clock expiry, then releases the lock.
  The consumer returns HTTP403; no fabricated clock or expiry mutation is used.
- Injects an AFTER INSERT image-audit failure after canonical Claim/edge
  appends. HTTP503 leaves all canonical counts and the public original history
  unchanged. Removing the test-only trigger permits the original signed
  correction and the rest of the cold/retry/history/evidence journey to pass.

Both authorization paths already rechecked their grants correctly; these
scenarios needed no production fix. The three read-only acceptance receipts in
the table below retain identical before/after source identities. Receipt files
use the existing durable-gate
directory and the `.json` suffix; each records the exact command and environment
configuration file alongside its log.

| Receipt stem | Result | Log SHA256 |
| --- | --- | --- |
| `image-correction-authorization-20260914` | PASS, 102.534 s; initial IMPORT plus rollback case | `69ef7b948f382ba30a1c05e685b07e45e58b3c8b08ca3b3b41ca974162bd81a1` |
| `image-correction-reviewed-database-restart-20260914` | PASS, 80.283 s; actual PostgreSQL restart, same database/cluster, installed history and evidence | `abe7985b7639e2228d1c9b8f706a5b5b92fddc44126d10201f62d98374558575` |
| `image-correction-independent-grants-20260914` | PASS, 110.447 s; both IMPORT/REVIEW lock schedules, expiry and rollback | `8b2aad0f855eee99b6c3eec00fde03dc0615d37fb4e2d361d9ec66a4750d6c94` |

The first two use working-source SHA256
`882531cdd32d0e5f16c2f5af2fa0d601e04c51de05f0ec7386c28b6c2a7ef986`;
the independent-grants extension uses
`af1a49b67f372f2b27b092c238f1b97f02545cc71d64b0b876fbe694be143b8b`.
These receipts have test-only changes over b92435fd; they are not clean-HEAD
full-root results. Root lint/test and fixed-point follow-up review remain
required for the final test checkpoint. Managed root fmt passes in 4.831 s
(`image-correction-authority-checkpoint-fmt-20260914.json`, log SHA256
`839fc361149413d82f85798f0c6a6fa288d5c6175a0f473bf877d0a316f070da`);
the canonical C-02 manifest is regenerated with 668 files.

### Genuine fresh history consumer

At clean, unchanged b92435fd, the actual empty-conversation consumer performed
name selection, an exact-ID history query, authorized evidence retrieval and a
hash check of the selected MCAP. It described the original teaching and both
corrections, retaining each declared prior, HUMAN PROPOSED attribution and
`independently_observed=false`. Its prompt contained no answer, place, UUID or
grant. After independent public read revocation, a second empty conversation
returned HTTP403 without facts. The formerly authorized consumer also performed
a fresh query and refused to repeat its cached teaching. The host's before/after
canonical inventories match and both phases retained unexpired grants.

`image-correction-fresh-consumer-final-b92435fd-20260914.json` passes in
224.500 s; log SHA256
`b03ac36fa839fcd941880250d5d6a241ba30d5d2ed69a9898b5a5c9ae809eb13`.
The retained authorized audit has 24 public prompt/tool/final records, SHA256
`c05045fe3c80299f3495182d3e80d798dfa79c104a9f1e8c602a569980bd20ce`;
the separate denied audit has 14, SHA256
`27befa47f2d34a96e86fdbf96324d4bba85e3862b4609fd125fec29db1f4e629`.
Private evidence and transcript files are retained outside Git. Completion
nonces alone are not the evidence; the actual public tool calls and final
answers are retained. The exact MCAP digest remains the original recorded above.

Two preceding clean-b924 attempts remain failed orchestration evidence:
`image-correction-fresh-consumer-b92435fd-20260914` exited 101 after 257.861 s
(late root acknowledgement), and `image-correction-fresh-consumer-retry-b92435fd-20260914`
exited 101 after 256.889 s (the completion marker was written outside the
required control directory). Neither established the revoked phase. The final
run used the explicit correct completion path; no deadline or authorization
rule changed. These are actual model-consumer results over sealer-produced
fixture bytes with synthetic local HUMAN decisions and grants, not new phone
capture, empirical qualification, sandbox isolation or joint acceptance.

### Immutable package and producer handoff

The separately built clean-b924 package passes its build/identity receipt in
0.196 s (`image-correction-package-b92435fd-20260914.json`). The wheel is
187,778 bytes, SHA256
`fd44c17ee8a67ce5d9666ae9d2a634a93dc57c0fd59b5cd3bb1db4ccc62ad2d4`;
sdist is 142,907 bytes, SHA256
`9aed38d93f1de6bde1c1a93da16150619a769f9c9897e9c9186c6e4ab16db31e`;
embedded provenance is 15,236 bytes, SHA256
`8e9185403081ad92f0437b04a3c8af5ff0706a1dd74bdfe1ae72ef83e7581a15`.
Its 64 source entries match clean b92435fd. This records the separate retained
build; it does not claim the ephemeral test-installed wheel was byte-identical.

PR244 and the authorized existing
[Homewalk PR65 handoff](https://github.com/rohanparmar/Homewalk/pull/65#issuecomment-5655979728)
publish these pins, receiving/v7, exact routes/SDK calls, pre-existing correction
Event permission, typed old-reader refusals, results and limitations. The
previous producer/validator/source tuple remains explicitly acknowledged; the
new candidate does not silently advance Homewalk's agreed integration tuple.

## Standards

Independent read-only review of verified nonempty `b5ed0863...b92435fd` found
zero confirmed implementation-standard violations, one required evidence gap
and one possible Duplicated Code smell. The gap covered grant lock/expiry and
rollback cases, current database restart, actual fresh consumer and root test.
The new receipts above close the named narrow cases; root testing remains open.
The smell is the two short HTTP query wrappers' timeout/error/Vary handling.
Keeping these explicit wrappers avoids adding a generic response abstraction
for two bounded routes; this is an assessed heuristic, not a standards breach.

## Spec

Independent review of the same fixed scope found no incorrect implementation
or scope creep and one partial acceptance-evidence category matching the
missing cases above. M2-008 accepted-Belief projection was not silently claimed.
Source-policy evolution, withdrawal/wrong-OBJECT compensation, ACTIVE identity
correction/reversal, qualified LOOP-B and Homewalk-owned joint acceptance remain
whole-objective work. Root test is still required for this correction slice.

Review totals at b92435fd: Standards one evidence gap plus one heuristic;
Spec one evidence gap. Neither axis reported a confirmed implementation defect.

## Test-checkpoint review and lint repair

The DCO test/evidence checkpoint is `4b1c7ac8143d5e0a7adc1521d8925dffc12c983b`.
Both reviewers verified clean HEAD and the same branch-base comparison;
`b92435fd...4b1c7ac8` contains only tests, helper exposure, manifest and evidence.
They verified the new narrow receipts and retained the runtime conclusions.

### Standards follow-up

One documentation correction: the unchanged-source statement now names only
the three read-only acceptance receipts. The mutating fmt receipt properly
records different input/output working-source hashes. Required root lint/test
gates remain open; the prior bounded HTTP-wrapper duplication heuristic remains
assessed as above. No confirmed implementation-standard defect was identified.

### Spec follow-up

No implementation deviation or scope creep was identified. The named narrow
authorization, rollback, restart and fresh-consumer gaps are closed by verified
receipts and actual public tool transcripts. One acceptance-gate category remains:
the first current lint run failed and full root testing has not run.

`image-correction-authority-checkpoint-lint-20260914.json` records exit101 in
65.315 s at unchanged clean 4b1c7ac8, log SHA256
`268a9bf4a150f305c3cbc6ab094d3a3a281bdc02956f6cc2a6e3aa05140a77dc`.
Clippy pinpoints one similar local binding name and two implicit String clones
in the new test helper. The repair uses an explicit revocation-receipt name
and `String::clone`; no runtime behavior or test assertion changes. The compiler
diagnostics are the reproduction, so no speculative instrumentation or new
behavior test is added. Corrected root fmt/lint and the full root test remain
required. A prepared full-test configuration for 4b1c7ac8 was never launched.

Corrected managed root fmt passes in 4.436 s
(`image-correction-authority-repair-fmt-20260914.json`, log SHA256
`f4795cddf0c825d8ebd1acd7585bf7ecd3a595755b38b3f8bf0592a9ab50db8d`).
After canonical 668-file manifest regeneration/check, full root lint passes in
93.072 s (`image-correction-authority-repair-lint-20260914.json`, log SHA256
`0c96328de69536e457843eebeab01f01c9c19acf26b5eb26fa5f2a1fc390f20d`).
The lint source digest is unchanged before/after:
`670b99de03a67a5d13a89d8bf2a5b160d7d97a66cedf787a15e5de4c3d464d6e`.
This closes the three diagnosed Clippy errors. Full root testing remains open.

The two authorization runs' exact anonymous PostgreSQL volumes are removed
after terminal success, proven container absence and zero volume references.
The first uses its captured container mount; the later run uses the daemon's
exact named-container create/destroy and matching volume mount/unmount events.
Both were local anonymous volumes and were removed without force. Receipts:
`/tmp/engram-image-correction-authorization-20260914-cleanup.json` and
`/tmp/engram-image-correction-independent-grants-20260914-cleanup.json`.

## Full-root environment collision

Both reviewers verify the mechanical repair at clean
`4a47dbe819cdf844f1d84bd15c7147ec58b6ca3f`; the Standards wording finding is
closed and neither axis identifies a runtime/assertion change. The full root
command actually starts with installed-client integration, all three private
original paths and the frozen baseline enabled. It exits1 after 25.957 s in
`tests/security_baseline_selftest.py`, before the PostgreSQL phases:
`image-correction-full-4a47dbe8-20260914.json`, log SHA256
`0322e7922d0ae871adcad8fb7f3fbff9bf32c22db80803b30856edf6bc58e6ff`.
Its before/after clean source identity is identical. Six failures result from
the baseline variables matching the existing broad container-image environment
guard (`ENGRAM_*IMAGE*`). Earlier denial also masks the distinct TRIVY/BuildKit
and remote-Docker refusal controls.

The exact risk-acceptance self-test reproduces the same guard denial in 0.149 s
(`image-history-env-security-red-20260914.json`, log SHA256
`ffb92be70b29afc4968e998a2f183c79a81ad528ab890257e9fb015ec5fe540a`).
Rename only the test-only baseline inputs to
`ENGRAM_HOMEWALK_HISTORY_BASELINE_BINARY` and
`ENGRAM_HOMEWALK_HISTORY_BASELINE_SHA256` in the root selector and frozen-process
helper. The previous receiver still requires both an explicit absolute binary
path and its exact SHA256. The container-security guard and its negative tests
remain unchanged; no exception or environment filtering is added. Narrow
security/configured-baseline proof, corrected gates and the full root retry
remain required. The failed full run is retained as failed evidence.

With the renamed inputs, the complete existing security-baseline suite passes
all 27 tests in 7.810 s (`image-history-env-security-green-20260914.json`, log
SHA256 `8c59a45e2c0b1b424873f953314d5e32011ce7a8dbea4879f6dd61ad70a4c17d`).
The actual configured frozen-receiver journey then passes in 98.416 s
(`image-history-env-configured-20260914.json`, log SHA256
`68bd4fac9fc2fdb14207ea7440670ede54a56958104aa4030ca3a33900b8b74e`).
It starts the unchanged pinned older executable, observes correction200 before
old-read409, and completes current/old name and ID checks, installed cold
history/evidence, exact retries and independent revocation. Its working-source
digest is unchanged before/after:
`434a159b87a2d0a42b32938dc52aa8003d055926f1bfa9537c194bfff0e28635`.
The security scripts and all their existing assertions are byte-for-byte
unchanged. These passing narrow controls do not replace the full-root retry.

Managed root fmt then passes in 4.964 s (`image-history-env-fmt-20260914.json`,
log SHA256 `44f22789590fc0bb1762f5496987283ddad7ebffd2624c77d5def081311c2e7c`).
After canonical manifest regeneration/check, full root lint passes in 99.554 s
(`image-history-env-lint-20260914.json`, log SHA256
`aec0ed593c794f2cf9057951b5a6c41b3074b1154afcbf2f265d74c18ab976b1`).
Its before/after working-source digest is identical:
`4e9a4e13bcb34d30cc30ddd72321a81a06db4c0d147999ce5d91da461f6f628b`.
The configured run's exact captured anonymous PostgreSQL volume is also removed
without force after container absence and no-reference checks:
`/tmp/engram-image-history-env-configured-20260914-cleanup.json`.
The next full run uses the renamed pair and all original required opt-ins.

## Full-root database privilege matrix

The clean `c15564697d59f3189c78153cd255f7f2a1419938` full root run terminates
with exit3 after 380.751 seconds, at the exact `engram_app` column-privilege
matrix assertion in `tests/database_security.sql`. Its before/after source
identity is unchanged. Receipt: `image-correction-full-c1556469-20260914.json`;
log SHA256 `530c22075b270ad7732c46925924d06c6d011a36f5de5c8267c29dd338dc3d30`.
The earlier environment failure is passed; this remains a failed full gate.

An owned PostgreSQL instance bootstrapped through canonical `scripts/db.sh up`
reproduces that same assertion in 0.106 seconds. Comparing actual and expected
catalog entries finds exactly three omitted INSERT grants on
`memory_correction_audit`: `audit_contract_version`, `image_root_claim_id` and
`controller_grant_id`. Migration0045 explicitly grants these columns to its
invoker audit writer. Add only those three literals to the independent expected
matrix. The migration, runtime privileges, bidirectional set comparison and
all prior expected grants remain unchanged.

The diagnostic seam is the existing database security assertion against the
actual migrated catalog. The private reproducer executes the original security
SQL through this assertion, without the unrelated later fixture operations:
`python3 /tmp/engram-image-history-acl-20260914.py check`. Its canonical bootstrap
log and exact owned container/mount identity are retained under
`/tmp/engram-image-history-acl-20260914/`. The repaired assertion passes in
0.097 seconds. Transactional negative controls independently add an unexpected
UPDATE grant and remove a required INSERT grant; both still produce the exact
matrix assertion, and disconnect rolls back each injected change. No product
data, source permission, RLS policy, consent or retained teaching is modified.

| Receipt under `/tmp/engram-durable-gates-20260913/` | Exit / seconds | Log SHA256 |
| --- | --- | --- |
| `image-history-acl-red-20260914.json` | 3 / 0.106 | `6d9e8c58c60c32a6662e7bf98e986d425834e0d9df5c7eb13620973ccbcecf2f` |
| `image-history-acl-green-20260914.json` | 0 / 0.097 | `6a924a1f530d1d31630ef28df0fb8df8f0588692d0a21f720cfdd90becf201e9` |
| `image-history-acl-extra-grant-20260914.json` | 3 / 0.117, expected refusal | `33c08ec4f8806b9a167efbc62e7f6a68955e16a1976a3d9ddf614d49687cce9a` |
| `image-history-acl-missing-grant-20260914.json` | 3 / 0.110, expected refusal | `66d223f0d48a5209408681d65686614055b2c167b23024cd65808116d71733ab` |

Each of these read-only source checks records identical before/after working
source identities. Full migration/security testing, managed root fmt/lint/test
and independent review remain required. This narrow repair establishes no new
physical qualification, observation record or joint integration acceptance.

The complete existing `bash tests/database_migrations.sh` then passes in
73.151 seconds (`image-history-acl-migrations-20260914.json`), including fresh
apply/rerun, upgrade/repair receipts, generated snapshot and restored-catalog
equivalence, the entire database security/invariant SQL, role/RLS/ACL controls,
concurrent migration and atomic failure. Log SHA256:
`3f25df0cd76cfa1e32e8fa1be3dddfef1de3fc61b7d35b898089dd59c8adecc4`.
Its before/after working-source digest is identical:
`827ffdf6b8a6bac4a68d4510ad7077e065ff105bc1a4e09a23d024dc2c722e32`.
The two injected privilege mutations are confirmed rolled back. Both owned
containers are absent and their exact recorded volumes are removed without
force after no-reference checks; receipt
`/tmp/engram-image-history-acl-20260914-cleanup.json`. The reproducer and logs
remain explicitly private diagnostic artifacts outside the product checkout.

Managed root fmt passes in 5.003 seconds (`image-history-acl-fmt-20260914.json`,
log SHA256 `9180ed21c45447121f9166b9448b2e869517f435a27c2c68163e1578509de866`).
The first lint invocation incorrectly inherits the full-test package-integration
opt-in; its bare Python package-test call lacks `jsonschema` and exits1 after
7.479 seconds (`image-history-acl-lint-20260914.json`, log SHA256
`1a9900c03301871dd7386063339f8cb8796a8ec7e1d333fb2294a10a59831f5a`).
Restore the established static-lint configuration with that optional integration
flag set to zero. No test or dependency code changes. Actual installed-package
integration remains mandatory and enabled by the full root test's explicit
`uv run --group conformance --group docs` call.

Corrected managed root lint passes in 98.231 seconds
(`image-history-acl-lint-retry-20260914.json`, log SHA256
`95fb0f749732f782f8191bbb547bd93201c24fd0e48084341609f3baf499b7d0`).
Both fmt and corrected lint retain identical before/after working-source digest
`4b21a92fc7270632d0d0ec05e43b21ea2d3704bd6f5eba7185c39b84ccb0219a`.
The three-entry repair is ready for independent fixed-point review and the
clean-HEAD full root retry with all personal, package and frozen-reader opt-ins.

## Terminal full-root acceptance at d56999c0

The unchanged clean source `d56999c0fcb8829d54dbc20a37718537ce600c0c`
passes the complete managed root test with exit0 in **4900.414 seconds**,
ending `2026-09-14T17:05:48.961738Z`. Both before/after HEADs, clean status
and working-source digest match. Exact command:

```sh
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just test
```

The terminal receipt is
`/tmp/engram-durable-gates-20260913/image-correction-full-d56999c0-20260914.json`.
Log SHA256:
`f7c4dd3d24002fd68645bdb3727efa0dcf1077a9c8a8d04fc38c730917388ad9`.
A content-verified copy of its receipt, complete log, exact configuration,
resource-ownership record and independent reviews is retained at
`/Users/rohanparmar/Documents/Codex/engram-validation-20260914/image-correction-full-d56999c0/`.
No private capture or credential bytes are added to Git.

The run executes 428 exact site-ledger acceptance invocations, including four
actual database-process restart cases, all original personal-source inputs and
both frozen-reader schedules. All 35 fresh-database projection guard cases,
installed-package integration, migration/security, telemetry, four-language
golden conformance and 256 seeded property cases pass. The optional separate
persistent-demo real-services test is skipped because
`ENGRAM_PERSISTENT_DEMO_INTEGRATION` is unset; its other six tests pass. Mise
skips four unavailable platform entries; lockfile drift rejection passes.
The ignored Rust PostgreSQL cases are exercised separately by the explicit
PostgreSQL harness; the ordinary Cargo run's ignored count is not their proof.

Both independent review axes used fixed base
`b5ed08630d22d9a1a474b78dd124a94dca8e74de` through clean d56999c0 and found
no new implementation or scope deviations. Their retained review reports
correctly recorded the full test as still running at review time. This terminal
receipt closes that specific evidence gap. Earlier failed full runs and lint
invocations remain recorded above. The prior HTTP-wrapper duplication heuristic
remains assessed in the review record.

This pass validates the configured receiver slice, preserving HUMAN PROPOSED
attribution, exact original evidence, independent current grants and conservative
rollback compatibility. It does not establish accepted Beliefs, empirical
physical observations, native identity reassignment/reversal, policy evolution,
or Homewalk-owned joint LOOP-A/LOOP-B acceptance. The real fresh conversational
receipt at b92435fd remains separately identified; deterministic full tests do
not substitute for it. The acknowledged producer/validator/publication tuple
remains `3def75f / 29ffae6 / 58e01bc`, and phone interaction remains paused.

Documentation-only publication passes managed root fmt in 5.247 seconds and
lint in 113.085 seconds. Receipts are
`image-correction-terminal-docs-fmt-20260914.json` and
`image-correction-terminal-docs-lint-20260914.json`; log SHA256 values are
`796d4447594f1996d2ee6f50765867803f6d5e02eb2dcbe64e6fb1f060246f4c`
and `c5aa222bd418196de4cac2f981f638316b0a32ccfce108591c664544ae4fed25`.
Only this report and the engineering ledger change from tested d56999c0;
no runtime, SDK, machine-contract or test source changes. The full test is
not rerun solely for these terminal evidence additions.

All 49 recorded full-gate containers are absent. Four associated anonymous
volumes had already been removed by their harnesses; the remaining 45 were
removed without force after exact ownership and zero-reference checks. All
49 recorded volume names are now absent. Receipt:
`/tmp/engram-image-correction-full-d56999c0-20260914-cleanup.json`, also copied
to the verified evidence archive. Bind-mounted source directories and all
unrelated resources are preserved.
