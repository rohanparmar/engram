# Authenticated current-consent receiver (unreleased v1)

Development checkpoint: enrollment, pre-I/O checking, final transaction bridge,
cumulative append, later manifest bindings and terminal suspension are implemented.
Eighteen dedicated PostgreSQL cases cover local authority, expiry, lock ordering,
retry/history, exact corpus limits and role/ticket isolation; author-lane results
are recorded separately from the pending combined fixed gates. Seven implemented
receiving shapes are closed by
`config/schema/homewalk-current-consent-v1.schema.json`, with mandatory Python
conformance and public Rust profile-decoder tests. The requirements below do not
assert completed campaign acceptance or production activation.

`engram.current-consent-owner/v1` is the Engram-owned receiving protocol assigned
by C-02 for E-03/E-17. It does not release EMP, change native record semantics,
activate production authority, or establish that Homewalk has adopted it.
Homewalk must consume the exact reviewed contract, schema and implementation
revision in the delivery lock. Real authority qualification, native adoption and
cross-repository acceptance remain NOT_RUN.

## What an enrollment means

Installing keys is not enrollment. An authenticated enrollment binds one Engram
tenant/site and native tenant/site/session to its complete participant set,
exact original manifest and imported revision, exact original native corpus,
per-participant authority/key/attestation/verifier sources, allowed operation /
native purpose / zone / Engram-purpose mappings, and retention/deletion policy
identity. Training is denied by this receiving profile. MODEL, ordinary HUMAN
review, IMPORT/REVIEW capabilities, speech, presence and OPTIONAL labels cannot
enroll authority.

The coverage agreement is an actual retained, verifier-signed source, not an
HTTP Boolean, offline install assertion, guessed TTL or file watermark. Its
`coverage_protocol` names this contract and commits its signers to all of these
obligations:

1. The named authority has verified the participant/representative relationship,
   exact attestation evidence, complete initial history and exact initial native
   revocation head. It has explicitly delegated the listed Engram uses to this
   named receiving decision owner; that delegation does not silently supersede
   unrelated native consent decisions or purposes.
2. Every in-scope withdrawal must synchronously reach this receiver and obtain
   its committed append receipt **before** native acknowledgment of withdrawal.
   Native processing must not acknowledge a withdrawal while deferring delivery
   to an eventual/background queue. A disconnected receiver prevents completion
   of the corresponding protected-use/withdrawal protocol, not consent checks.
3. No out-of-band grant, replacement snapshot or independent per-manifest
   enrollment may reset receiver history. Each later source record is submitted
   by its enrolled authority, with the exact expected receiver revision/head.
   An earlier applicable withdrawal remains effective despite a later grant.
4. The receiver's session lock defines the commit order between delivered
   withdrawals and Engram effects. This does not predict network arrival or
   protect a withdrawal never delivered by an upstream that violates the
   agreement. Homewalk must implement and qualify its side before real use.

A signature proves who signed bytes, not legal sufficiency or actual remote
behavior. The receiver enforces exact cryptographic/source/baseline bindings,
monotone append-only state and serialization. Enrollment is not automatically
performed at startup. The positive tests explicitly provision synthetic local
authority and execute these real mechanics; there is no synthetic-allow branch.

An initial native corpus may contain participants but no consent or revocation
records. Enrollment still validates every participant authority's native ID,
closed basis and attestation-method vocabulary, same-site scope and SELF versus
representative relationship through the shared native consistency validator.
Matching verifier text alone cannot make an invalid authority description valid.
A valid empty baseline can enroll but does not permit protected use. These
intrinsic consistency checks do not establish legal or current authority.

## Wire and retained source identities

The closed startup profile is `engram.current-consent-authority/v1`. It pins
separate enrollment/verifier actors, Ed25519 keys and exclusive key-validity
intervals, the receiver actor, native source revision and the protected
`source_purpose`. The receiver is local-only until separately qualified TLS and
real deployment exist. No profile can turn itself into an enrolled authority.
The explicit `engram.current-consent-authority/v2` selection pins the aa9 native
revision while retaining these v1 signed command shapes. The public one-shot
[consent operator](local-operator.md#original-consent-sources-and-signed-journal-commands)
admits original signed source Events and submits exact enrollment, append, binding
and suspension commands. It performs no signing or automatic enrollment.

Enrollment, cumulative append and later manifest-binding commands retain exact
UTF-8 JSON bytes. Detached Ed25519 signatures cover domain-separated command
bytes and the exact installed-profile SHA-256; signatures are never reconstructed
from decoded JSON. Unknown/duplicate fields and unsupported versions fail closed.
Each native corpus is validated by the existing full native consumer; its raw
SHA-256 is distinct from the native self-hashes and the Engram journal head.
Every original command, signature, corpus and source binding is immutable.

Each source supplies canonical base64 of exact original bytes and references a retained canonical
EvidenceObject Event and evidence ID. The receiver loads the actual canonical
Event wire and admission receipts, verifies its schema/signature and expected
actor, then matches the exact EvidenceObject hash/length/scope to supplied bytes.
Those retained source Events do not themselves delegate authority: the separately
closed coverage/delegation receipt must bind every enrolled fact. No new authority
Event is smuggled into the existing Homewalk capture/review source profiles.

The pinned native source is Homewalk
`fceb11b0879f276d4a7094dfaada74a9c7df1810`. Original participant, consent,
revocation, audit and QUEUED deletion bytes/hashes retain that source's semantics.
The Engram journal head is a separate framed digest, not the native Swift
repository snapshot hash or an invented native audit head.

## One session, multiple immutable manifest bindings

The authoritative enrollment/session key excludes controller token, request
purpose and imported manifest revision. Authenticated `BIND_MANIFEST` commands
append an exact `(imported_revision, manifest_sha256)` and its original historical
corpus under the existing authority; they never reset the cumulative current
corpus or withdrawals. Historical records must already be exact known records,
and the complete participant coverage must match. Reusing a revision with changed
bytes conflicts. Earlier bindings and historical receipt bytes remain addressable.

## Checking and transaction order

### Explicit original history with an independently authorized current grant

The additive local `engram.current-consent-owner/v2` is selected only by an
enrollment/v2 command under the explicit 2271d48 authority/v4. Its closed shapes
are in `config/schema/homewalk-current-consent-v2.schema.json`. Previous enrollment,
coverage and authority profiles retain their exact v1 meanings. The four coverage
obligations above, source authentication, immutable session identity, no-reset
rule, session locks, database clock and final transaction rechecks still apply.

Enrollment/v2 adds a required `historical_corpus` Source to the existing fields.
That source retains the exact original corpus, including native proof hashes that
may predate Engram enrollment. `corpus` is a separate cumulative initial current
corpus. Both are independently retained enrollment-signer EvidenceObject sources.
All historical participant values, consent records and revocations must appear
unchanged, with no omitted or duplicate identity, in the current corpus. Native
intrinsic validation still checks both corpora. Original proof hashes are never
rewritten or treated as current controller delegation.

Each participant has exactly one additional, independently authorized GRANTED
record. Its participant-signed attestation/v2 binds the exact authority-profile
hash, enrollment, imported revision, original manifest and historical-corpus
hashes, complete controller key, use mappings, deletion-policy identity, denied
training and explicit consent/revocation assertions. `current_grant_intent` holds
every native semantic grant field, excluding only the two top-level derived
hashes and the two nested authority proof hashes. All nested shapes are closed.
The existing verifier-signed delegation/v1 binds this exact attestation to the
participant, authority, native scope and controller signing key.

Complete the grant with those two proof hashes, then compute its existing native
record and operation hashes. Coverage/v2 binds both raw corpus hashes and the
exact installed authority, retaining all existing coverage fields; its sorted
`current_grants` list contains one participant/consent ID/native-record hash/
attestation hash/delegation hash binding per participant. The owner compares the
complete validated grant projection to the exact signed intent. Native hashing
and original bytes retain their existing meaning. Construction order is
intent → attestation → delegation → completed grant → current corpus → coverage
→ signed enrollment; no proof contains a hash that depends on itself.

The initial journal head retains the current corpus, while its immutable manifest
binding retains the separately authenticated historical bytes. Every current-use
check requires the native evaluator's selected grant hashes to be the independently
authorized current grants. Historical grants alone never permit use. Applicable
historical withdrawals still deny use after a later grant; current grant and
retention expiry remain exclusive. Append/v1 under this enrollment can add
properly authenticated withdrawals and preserves all records; it cannot add a
different grant without a separately implemented intent contract. Later manifest
bindings still require an exact former current head and do not reset history.

This version does not establish a real participant relationship, actual upstream
withdrawal synchronization, production retention policy or legal sufficiency.
Those remain explicit authority inputs and qualification requirements. Original
producer material with synthetic current test keys is a distinct evidence class
from real participant authority and joint memory-loop acceptance.

Before protected document I/O, the short owner transaction checks the trusted
enrolled session, exact authenticated assertion's manifest hash/imported revision,
authority-owned complete participants and installed use mapping against the
latest cumulative state. It may return the protected original historical corpus
to the internal owner for exact receipt recomputation; neither those bytes nor a
returned head are permits. This transaction ends before long document I/O.

Final checking uses the effects transaction, explicitly READ COMMITTED. It takes
the same domain-separated session/enrollment locks as every writer, **then** reads
the current head, compares the complete actually verified manifest scope/raw hash /
participants to the enrolled binding, and evaluates current native records using
database `clock_timestamp()` after lock waits. It rechecks after any other blocking
work, immediately before commit. No transaction-start clock, caller clock, reusable
permit or prior pre-I/O result can bypass that check. Native grant and retention
expiry remain exclusive; latest DENIED cannot fall back to an earlier grant.

Negative native import receipts also keep this lock in their receipt transaction
and recheck after receipt writes; terminal native reconciliation consults current
consent without reopening or reversing quarantine. Their private metadata-only
check evaluates the exact enrolled request and current corpus, but cannot qualify
unverified manifest bytes or authorize successful import effects. The separate
controller-authorized receipt GET remains read-only and never resumes a use.

Withdrawals atomically append the current head and their native deletion-request
identities to the append-only outbox. QUEUED is not deletion execution: derived
memory invalidation, payload erasure, backups, legal holds and downstream receipts
remain separate E-17/M13-003 work and acceptance.

`engram.current-consent-suspension/v1` is a closed, enrollment-key-signed command
with `enrollment_id`, `request_id`, `expected_revision`, `expected_head_sha256`
and reason `AUTHORITY_WITHDRAWN` or `COVERAGE_INTERRUPTED`. It appends terminal
SUSPENDED state under the same lock, retaining the exact current native corpus.
There is no resume, replacement enrollment or independent manifest reset. Exact
retry returns the same append identity; changed bytes conflict. Only the installed
enrollment key must remain current for suspension, because withdrawing delegated
use cannot depend on a still-current participant or verifier key. This does not
create a native revocation record or a deletion-request identity. The receiving
deployment must suspend before using a coverage arrangement known to be interrupted;
actual upstream synchronization and authority qualification remain NOT_RUN.

## Database isolation

Migration 0036 creates a distinct NOLOGIN/NOBYPASSRLS consent receiver role.
Ordinary `engram_app`, `engram_readonly` and PUBLIC receive no journal SELECT or
INSERT rights. Deployment must explicitly provision the trusted receiver login's
role membership; the migration does not grant consent rights to import clients.
Only the separate receiver connection selects that role. Ordinary effects
transactions cannot select it. The final bridge uses an internal random read
ticket bound to the exact backend/transaction and actor/site/purpose/profile /
session/manifest/revision/import-request identity. A narrowly privileged
SECURITY DEFINER function obtains the session lock in the effects transaction
and reads current state afterward, restoring every temporary caller GUC. The
ticket authorizes that owner read only, not protected use; Rust must reevaluate
native current state after waits and immediately before commit. This bridge's
Rust consumer has local adversarial transaction and both lock-order regressions;
independent integrated review and the complete fixed gate remain separate evidence.

Forced RLS binds tenant/site/receiver actor, deliberately not a caller-purpose
filter. Thus ALL-purpose withdrawal cannot disappear when a different controller
token or purpose requests use. This is a separate owner scope, not a wildcard or
broadening of ordinary Event/evidence/import RLS. Canonical source resolution still
uses its exact independently provisioned consent-source purpose. Immutable guards
prohibit UPDATE, DELETE and TRUNCATE. No owner/superuser bypass is used by runtime.

Migration 0041 gives this receiver role SELECT on exactly `events`,
`event_admission_records`, `actors`, `evidence_objects` and
`site_event_local_policy`, with restrictive canonical `context_matches` RLS and
the required context-function EXECUTE. The source-read transaction retains the
receiver role and sets the authority's source purpose; it restores journal owner
scope before writes. No app membership, source write or other canonical table
access is granted. Source admission uses a separately validated app-only login.

## Source provenance and limits

Primary source: [native participant-consent contract](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/docs/contracts/participant-consent.md)
and [processing owner](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/consent_records_contract.py).
The receiving protocol is Engram-authored; no upstream source is vendored, executed
or relabeled as a qualified fixture. The existing native 64-participant /
4096-consent / 4096-revocation limits remain. The installed corpus-byte budget is
explicit and capped at 64 MiB; failures never silently truncate historical state.
