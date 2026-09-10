# E-05 current native identity report

Status: bounded implementation locally verified; draft delivery. Integrated gates and task/campaign acceptance remain pending.
Base: `6c407c70be1c3549083e841e559d5c75e5ab3ced`.
Branch: `task/E-05-current-native-identity-report`.

## Assigned scope

Implement the explicitly approved bounded E-05 design: current SUBJECT/OBJECT
identity reporting for CONFIRM_NEW and active unreversed CONFIRM_SAME through
actual canonical owners. Full E-04/C-03 dependencies and broader E-05 acceptance
remain open. Homewalk is on another laptop; no Homewalk files or private captures
are required or accessed for this Engram-owned work.

The public local `HomewalkAdmissionStore::qualify_native_reviews` consumes a
retained REVIEW_PENDING import, reopens native originals/current consent and
existing canonical evidence, and returns a separate typed local report. Native,
model and missing-profile qualification guards remain. No protocol/schema or
validator v1 reason catalog change. Entity-valued endpoints remain unqualified
when only SUBJECT identity is checked. No missing mapping or Segment is repaired.
The existing HUMAN-source Claim consumer retains its CONFIRM_NEW-only guard.

## Read-only application effects and existing consent tickets

The report uses an ordinary scoped READ COMMITTED transaction, including canonical
projection locks; it does not use PostgreSQL READ ONLY mode. No canonical Event,
Entity, hypothesis, resolution, merge/split, mapping, Segment/index, Claim, Belief,
or import key/receipt mutation is permitted.

Existing current-consent checks necessarily call `issue_read_request` in
`services/hub/src/homewalk/consent/bridge.rs`. The separately credentialed owner
records an immutable ticket hash bound to caller transaction ID, backend PID,
actor/purpose, profile, native session, imported revision, manifest and request
hash. `read_current_consent` authenticates those bindings and locks the native
session before returning the current corpus. The ticket is not an exported
permit. Existing records remain immutable; no cleanup or retention change is
introduced. Owner ticket commits can survive a denied or rolled-back application
read. A denial before reaching the consent owner need not produce a ticket.

No-write tests compare every `engram` table (including lineage children, source
admission, model bindings and consent heads), excluding only this existing
operational `homewalk_consent_read_requests` table. This exception preserves the
normative consent owner; it does not authorize another audit pipeline.

## Development evidence

External receipts: `/Users/rohanparmar/Desktop/engram-integrated-evidence/2026-09-10-e05-current-identity/`.
Narrow builds use a private Cargo target, two jobs, fixed base Git SHA and truthful
`ENGRAM_BUILD_GIT_DIRTY=1`. These are dirty development checks, not fixed-commit
certificates. No source is mislabeled clean. The parent owns final integrated
fmt/lint/test and independent review; no shared Cargo target is used.

01: actual missing public report types/method RED plus a test-module path setup
error. 02: corrected registration, RED solely missing report types/method.
03/04: implementation compiler feedback (error conversion, canonical resolution
accessor, report Debug). 05: runtime runner built the implementation but test
compilation found two temporary slice lifetimes in race fixtures; no test result
is claimed from that attempt. 06: NEW public method PASS (3.93s). 07: SAME runtime AccessDenied. Temporary
value-free stage probes in 08–10 isolated order-sensitive derived hypothesis
comparison: signed MODEL probabilities were `[NEW, known]`, canonical SQL reload
was `[known, NEW]`. The fix reuses the existing canonical `same_hypothesis`
comparator (all fields and exact probabilities retained); source signatures and
wire hashes are unchanged. 11: SAME PASS (5.08s). Temporary probes were removed.

12: reversal fixture failed before the report because the prior HUMAN review had
no normalized compensation evidence. The corrected fixture admits a separate
signed HUMAN source Event with the real camera reference, qualifies its distinct
legacy batch through existing evidence owners, then calls the canonical public
reversal owner. No positive canonical rows are manufactured by SQL.

13: cold reconstructed owners PASS (4.29s). 14: eleven exact mapping/canonical
lineage substitutions refused with no application changes (15.85s). 15: rejected,
unresolved, entity-value endpoint and missing-mapping cases passed; the next
selector failed compilation because the coauthor compensation fixture referenced
a nonexistent registration function. This was mixed-source development evidence,
not a frozen batch acceptance result. The compile receipt is retained.

16: no tests ran: Docker could list `engram-db:m0-007-test` but could not inspect
that tag. The existing image was verified by content identity and used through
`ENGRAM_DATABASE_TEST_IMAGE` without rebuilding or retagging:
`sha256:57261117f339013f71aff60810d87288e4db0c6f3d5ba4d74e5bd0d396c244c3`.
17: all sixteen pending selectors passed, including real compensation/reversal,
projection-lock ordering, current-consent serialization, missing normalization
without repair, probability changes/duplicate keys, visible multi-purpose SAME
targets, exact observed receiving scope and all current source refusals. Whole
Hub Rust source hashes before/after this batch were identical; individual logs,
exit results, elapsed time and SHA256 identities are retained externally.

These receipts are development evidence. Final complete frozen-source narrow
validation, independent reviews and integrated gates remain pending.

## Historical development coverage matrix (superseded by final results below)

- Development PASS: NEW exact current identity, no writes, retry/cold reopen.
- Development PASS: SAME exact observed/resolved lineage, native/model UNKNOWN, no writes.
- Development PASS: actual canonical reversal and projection-lock race lose stale currentness.
- Development PASS: NEW noncurrent and SAME noncurrent target/hidden Entity.
- Development PASS: current controller, source-policy, MODEL binding, native consent and original-byte refusals; consent serialization.
- Development PASS: exact candidate/source/review/assessment/mapping/index lineage and probability corruption refusals. Producer/session/kind isolation added; pending run. Superseding review effects remain unsupported and fail closed; no correction workflow is claimed.
- Development PASS: missing retained normalization/mapping stays unavailable without repair. Missing configured identity owner added; pending run.
- Development PASS: rejected/unresolved states and unknown entity-value endpoints. Other slots/kinds have no implemented authoritative identity endpoint; the retained SUBJECT/OBJECT mapping admission contract is unchanged.
- Development PASS: existing standalone v1 qualifier retains identity/native/model UNKNOWN. Added current SAME versus HUMAN consumer refusal; pending run alongside the existing NEW positive. Validator catalog and machine contracts have no diff.
- Pending: crossed two-candidate projection ordering through the actual public method, with owner-created targets and signed source batches.
- Required narrow checks, independent two-axis review, fixed-source parent gates,
  manifest regeneration and final DCO source provenance.

## Safety and approval boundary

No new locked decision, receiving policy, retention rule, model promotion, action
permission or wire protocol release is proposed. The user's bounded assignment
covers implementation; human approval requirements in AGENTS/GOVERNANCE remain
unchanged. Current identity is point-in-time source-linked canonical evidence,
not present physical location, native/model qualification or reusable Authority.

## Currentness and compatibility decisions

The new local report is `engram.homewalk-current-identity-report/v1`. It exposes
exact candidate and source selectors; declared external identity; observed and
resolved canonical Entity IDs; hypothesis, resolution, optional merge, declaration,
assessment, review and signed mapping Event IDs; MODEL/HUMAN actors; normalized
observation Segment; exact signed mapping-wire SHA256; and database check time.
It is returned only after the scoped transaction commits. Caller world time
continues to evaluate candidate world-valid-time; it is not the identity clock.

Existing external-identity advisory keys are acquired in deterministic order.
All observed/SAME-target Entity IDs are gathered before one sorted canonical
projection-lock acquisition. Projection locks and canonical owner reads preserve
one atomic point-in-time view; current controller, source/model binding and native
consent are rechecked before commit. No new lock namespace or privilege grant is
introduced. A subsequent call rechecks current state; a prior report is never a
permission token. A reversed merge, retired observation or inactive target loses
`Current`; no merge chain is followed to invent a new target.

The observed source retains its exact receiving purpose and privacy scope. A
SAME target instead follows canonical visibility/purpose semantics; it may be a
schema-valid visible multi-purpose target. The compatibility fixture widens only
an already owner-created target administratively, then calls the ordinary scoped
public report. This is not evidence of a public scope-expansion/grant workflow.

The typed SUBJECT/OBJECT result does not qualify an external or canonical
entity-valued endpoint. Existing validator reasons continue to report that missing
obligation. Native, MODEL, profile and acceptance requirements remain independently
unfulfilled; no candidate gains SUPPORT merely from this current identity report.


## Independent review corrections

Independent Spec review found existing normalization inconsistency was mapped to
UNKNOWN and required during-call currentness coverage was incomplete. Standards
review required positive scalar/SUBJECT composition evidence. Root-owned RED
`19-root-corruption-red.log` confirms a real public-method failure: changed
retained Segment metadata became UNKNOWN instead of an error (2.72s test,
wrapper exit 1; source hash unchanged). This was not a fixture or compilation
failure. The original receipt and all prior development evidence remain retained.

The canonical evidence reopening owner now distinguishes missing normalization
with an explicit private `Option` result. Only an absent exact scoped index is
`None`; an existing index with inconsistent Segment, association, selector or
metadata returns `Corrupt`. Catalog failures, including a generic `NotFound`, stay
errors. The report maps only `None` to the unchanged v1 source-unavailable reason;
the HUMAN consumer retains its previous access-denial behavior for either absence
or error. No canonical records are created or repaired.

New public-method negative regressions cover Segment metadata, Segment selector
and association inconsistency. A separate signed traversable/boolean candidate
checks positive SUBJECT-only composition: identity-owner-unavailable is removed,
while type validity, native/model UNKNOWN and no canonical writes are explicit.
During-call supported controller/owner-key currentness and explicitly labeled
storage/visibility tests are being added; their runtime results remain pending.


The initial full narrow run 18 was interrupted without a recoverable process exit
status: 23 cases passed and a 24th started without a result. Its source map was
unchanged; the root retained the interruption/container evidence and removed only
the verified abandoned test container. It is not a completed gate. Subsequent
runtime commands are root-owned with durable terminal receipts.

The review successor registers 36 exact new selectors in the same shared gate
list. The four during-call cases pause authorized original-byte reads while the
actual controller revoke owner serializes, a finite mapping owner reaches its
real database-clock expiry, or explicitly labeled source-visibility/MODEL-index
faults are introduced. Historical signed source validity is not reinterpreted as
current lifecycle revocation; immutable registration faults are not promotion or
revocation acceptance evidence. These added cases are authored, not yet observed
passing. Cargo formatting, ShellCheck for the shared selector/gate scripts, diff
check and canonical C-02 refresh (331 files) passed before the successor freeze.


Review run 20 passed all three corruption negatives, then found an invalid scalar
fixture before report execution: traversable requires a source-frame identifier
and finite validity. The fixture now supplies both under the unchanged closed
schema. Root run 21 observed scalar composition PASS (2.49s), then the required
multi-selector RED (4.53s): first-source absence masked later existing corruption.
The frozen source remained unchanged in both root-owned runs.

The evidence owner now records absence while continuing every remaining source's
verification, existing-record validation and final source recheck. It returns
`None` only after completing the traversal without another error; no partially
normalized prefix is returned or persisted. The regression first demonstrates
true first-source absence remains UNKNOWN without repair, then corrupts a later
existing Segment and requires an error. The final shared list contains 37 new
selectors; the root final narrow run adds the existing HUMAN NEW positive case.
Final GREEN and both review axes remain pending at this freeze.


## Final local validation and independent review

Root-owned run 22 completed all **38 exact cases** successfully in **181.7897s**:
37 new current-identity selectors plus the existing native mapping CONFIRM_NEW
baseline. The exact-selector receipt checks every expected case and its single
passing result; an initial indexing error in the receipt checker was corrected
without rerunning tests. Full frozen source map22 stayed unchanged throughout.
The final log SHA256 is
`d3db5bfc2df11cb54b1b0bddf9117a1d43f5b64c5b939b38619cc5392fcc62ac`.

A delivery audit corrected an inaccurate description of that 38th case: it was
`native_mapping::native_mapping_confirm_new_writes_real_source_bound_identity_effect`,
not the existing HUMAN-source Claim positive. Root run 24 separately passed the required fully qualified HUMAN NEW Claim
positive in 3.81s (wrapper8.678s, exit0), against unchanged non-documentation
source. Run23 used an incomplete selector and was rejected by the harness before
compilation; its receipt is preserved as a harness mistake, not a test failure.
The final total is **39 distinct passing checks**:37new plus native NEW mapping
and HUMAN NEW Claim baselines. The original38-case command receipt and historical
reviewer wording remain preserved rather than rewritten. Run24 log SHA256:
`dbae82efea5194218a3df11db5abcb16098b55247baba1e0bedbdf4da6d8728d`.

Independent final Spec and Standards reviews found **zero remaining confirmed
implementation findings** in the bounded slice. Their final22 review files are
read together with the original full-diff reviews, successor reviews and Spec
applicability addendum. The subsequently completed runtime receipts discharge the
reviewers' pending local runtime-evidence condition, including the separate HUMAN
compatibility check above. They do not certify integrated or campaign acceptance.

Passing local coverage includes exact NEW/SAME lineage and wire hashes, cold owner
reconstruction, reversible canonical currentness, crossed-candidate projection
ordering, source/controller/consent/model checks, real during-call controller
serialization and mapping-owner expiry, missing/inconsistent normalization,
missing-first versus corrupt-later traversal, scalar SUBJECT composition, unknown
entity-valued endpoints and preservation of the HUMAN consumer's SAME refusal.
Source-visibility and immutable MODEL-index mutations remain explicitly negative
storage fixtures, not evidence of lifecycle APIs that do not exist.

Build provenance is base `6c407c70be1c3549083e841e559d5c75e5ab3ced`,
`ENGRAM_BUILD_GIT_DIRTY=1`, and fixed `SOURCE_DATE_EPOCH=1789035774`, with a private
Cargo target and two build jobs. These truthful frozen dirty-source receipts are
not relabeled as clean-commit build certificates. Delivery edits affect only
documentation and the evidence archive; a separate exact non-documentation source
comparison binds the committed implementation/tests to map22.

Full `just fmt`, `just lint`, `just test` and integration acceptance for this new
slice have not been claimed. The parent owns combined integration gates; ongoing
baseline6c checks do not certify this successor. Package Rust formatting,
ShellCheck for changed shell gates, diff checking and canonical C-02 verification
passed locally. Strict documentation links, both link/reference self-test groups and the strict
MkDocs build passed during delivery and are retained with its evidence.

No migration, wire protocol, generated client, dependency, policy or model pin
changes. Rollback removes the local report API/callers and new gate registrations;
there is no new persisted canonical data to migrate. Existing operational consent
read tickets retain their established immutable retention semantics. No physical
dispatch, real-site deployment, model promotion or new human-approval waiver is
introduced. Homewalk on the other laptop, native/model empirical qualification,
entity-valued identity endpoints, correction workflows and overall E-05/campaign
acceptance remain open.


## Durable archive and delivery binding

The [evidence archive](../campaigns/persistent-memory/evidence/e05-current-identity-20260910.tar.gz)
and its [member manifest](../campaigns/persistent-memory/evidence/e05-current-identity-20260910.manifest.json)
retain the approved design, original and final independent reviews, exact source
maps, development RED/failure/interruption receipts, root-owned final GREEN and
command wrappers. Archive member hashes are verified independently before the
DCO delivery commit. Logs contain only synthetic test material and disposable
local fixture credentials; no private Homewalk capture or third-party model
weights are included. Archive contents do not convert historical development
checks into qualification or clean-commit certificates.
