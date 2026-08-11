# Proposed Belief rebuild and signed-report contract

- **Status:** Draft
- **Authors:** Engram contributors
- **Created:** 2026-08-11
- **Discussion:** Pending
- **Supersedes:** None
- **Superseded by:** None

## Summary

This RFC proposes the internal M2-007 contract for proving that exact-v1
Belief projections are reconstructable from immutable typed replay input. A
rebuild runs in an isolated, read-only PostgreSQL snapshot, reloads Claims,
Claim/Evidence Edges, and validator bindings through the authoritative
`belief_history_replay_*` membership, invokes the versioned projector, and
compares exact canonical input and output bytes and hashes. It then emits one
bounded, domain-separated Ed25519-signed report.

The candidate never deletes or rewrites immutable history. It does not repair
or replace `beliefs_current`. A verified-current report is only evidence that a
future, separately authorized promotion operation may consume. A divergence
or historical verification is never promotion-eligible.

## Motivation

Current Beliefs are projections, not canonical history. M2-006 records exact
canonical input/output bytes, hashes, artifact receipts, and typed replay
membership, but persistence alone does not prove that the checked-in projector
can reconstruct those artifacts. M2-007 needs an operational proof that does
not risk deleting live materialization while the repair authority and
promotion transaction remain undefined.

A report-specific contract is required because the existing Event integrity
profile signs Event content under an Event-only domain and key-time rule. A
Belief rebuild report is neither an Event nor Authority.

## Detailed design

### Public operation

The projection-engine interface accepts one authenticated tenant, Site, actor,
and purpose plus one `RebuildPoint`:

- `Current` selects the immutable head revision for every exact stable Belief
  key in the frozen snapshot and also compares the complete current key set,
  history pointer, revision, canonical output bytes, and output hash.
- `RecordedThrough(t)` selects the last immutable revision recorded at or
  before exact record time `t`. It replays each revision's retained world
  evaluation target; it does not reinterpret `t` as world-valid time.

A truly empty or hidden scope fails and cannot produce a signed zero-row
success. For `Current` only, an empty immutable set with surviving current rows
instead produces a signed `UnexpectedCurrentBelief` witness. The candidate
buffers at most 10,000 head revisions in one operation and keeps the M2-006
per-revision limits of 256 Claims, 1,024 Edges, and 4,096 validator bindings.
Overflow fails rather than truncating.

### Snapshot and source selection

The PostgreSQL adapter starts one `SERIALIZABLE READ ONLY DEFERRABLE`
transaction and installs the authenticated tenant/Site/purpose context before
the first snapshot read. Head revisions are selected from immutable
`belief_history`, never inferred from `beliefs_current` or JSON. Within each
revision the adapter:

1. validates the exact projection and adjudicator artifact receipts;
2. reconstructs the structured target from the history row's subject,
   predicate, complete Scope, profile, and evaluation timestamp;
3. reloads Claims and Claim/Evidence Edges through typed replay membership and
   the native canonical source rows, including their protected parents;
4. reconstructs validator targets/results and checks their exact canonical
   target, result, and binding hashes;
5. invokes `project_owned_by`; and
6. compares regenerated canonical input bytes/hash and output bytes/hash with
   the immutable revision.

The query-only JSON replay manifest is never a reconstruction source.

### Divergence ordering and outcomes

The first divergent Belief is selected by the collision-safe order:

```text
(stable_key_sha256,
 stable_key_bytes,
 projection_revision,
 belief_history_id,
 belief_id)
```

The operation stops replay after that immutable-revision mismatch. For a
current rebuild it still loads the complete current key set so an earlier
missing or unexpected current key cannot be hidden. The closed divergence
kinds are immutable-input mismatch, projection-output mismatch, missing
current Belief, unexpected current Belief, current-projection mismatch, and
stored-state mismatch. A stored-state mismatch is signed only when the adapter
can safely retain a bounded Belief identity and receipts, such as an
artifact-receipt, stable-key, structured-head, typed Claim/Edge/validator
decode, or pure-projection mismatch. Malformed head identities, missing or
hidden typed membership/native parents, duplicate keys, empty/hidden historical
input, database failures, and overflow remain terminal errors rather than
inventing a divergence receipt from untrusted material.

Successful current and historical reports are distinct types. A divergent
report is also a distinct type and cannot be converted into verified-current
evidence. `VERIFIED_HISTORICAL` is a successful audit result but is explicitly
non-promotable.

### Set roots and report payload

Expected and rebuilt set roots are separate SHA-256 streams over the ordered
key/revision identities and their respective canonical input/output hashes.
On early divergence, the roots and examined count cover only the checked
prefix; they are not total scoped cardinality. Stored-preflight and
current-only divergence may legitimately have equal roots. The orphan-current
case reports count one with the empty-domain roots.
The canonical payload binds:

- the report payload profile;
- disposition;
- tenant, Site, actor, purpose, and rebuild point;
- exact report timestamp;
- examined Belief count;
- expected and rebuilt set roots; and
- the first divergence witness, when present.

Length-prefixed canonical binary fields are bounded to 16 KiB for the report
payload. The signed wire is bounded to the payload plus 256 bytes and contains
the exact payload, SHA-256, 16-byte key identity, and 64-byte signature. Parsers
reject a wrong domain, malformed lengths, truncation, trailing bytes,
payload/hash disagreement, weak or wrong keys, invalid signatures, and a
disposition inconsistent with the encoded rebuild point. A persisted
`VERIFIED_CURRENT` or `VERIFIED_HISTORICAL` wire is invalid unless its expected
and rebuilt roots are equal. Promotion consumers use
`verify_signed_report_wire_for` to bind the signature to the exact tenant,
Site, actor, purpose, and rebuild point they requested.

### Signature profile

The report uses Ed25519 and the existing public-key ID convention, but a
report-specific signature preimage:

```text
"ENGRAM\0BELIEF_REBUILD_REPORT_SIGNATURE\0V1\0"
|| report_payload_sha256
|| key_id
```

The CLI reads a raw 32-byte local signing seed only from a required file,
rejects symlinks and non-private Unix permissions, zeroes the loaded seed on
drop, and never accepts database URLs or signing material as raw command-line
values. Because this candidate uses `NoTls`, it accepts only explicit numeric
loopback or Unix-socket PostgreSQL endpoints. The signed report file is created
durably and atomically without overwriting an existing path.

This candidate defines integrity, not signer Authority. Production key
identity, custody, validity, rotation, revocation, and an HSM/KMS adapter remain
unresolved.

## Compatibility

No EMP field, generated binding, existing projection revision, or database
schema changes. The operation supports only exact-v1 `OWNED_BY_V1` revisions
whose projection/adjudicator artifact receipts match the checked-in
implementation. Legacy v0 rows are not relabeled or rebuilt by this profile.

The signed report is an internal Draft binary profile. Readers must reject an
unknown profile or noncanonical wire; there is no best-effort downgrade.

## Security, privacy, and safety

RLS scope is installed before reads. Hidden or missing native parents fail the
rebuild instead of shrinking input. Stable errors and `Debug` output redact
identifiers, Scope, database URLs, seed material, hashes, canonical bytes, and
signatures. A report does not reveal protected Claim values, grant Authority,
activate policy, or authorize physical action.

No repair or promotion database privilege is introduced. Migration `0015`
continues to reject deletion of v1 current Beliefs. A future promotion contract
must define authorization, source recheck, atomic repair, audit receipt, and
least-privilege execution without weakening append-only history.

## Validation and observability

Candidate validation covers exact matches, immutable-input and output
corruption, missing/unexpected/current drift, deterministic first divergence,
safe stored-head corruption, orphan-current/empty/hidden scope behavior,
historical non-promotion, duplicate stable keys, set roots, report signing and
in-memory verification, exact-scope persisted-wire verification, verified-root
equality, tampering, truncation, extension, point/disposition incoherence, CLI
secret and local-database boundaries, durable no-overwrite report writing, and
stable exit codes.

Formal acceptance additionally requires a fresh migrated PostgreSQL full
rebuild, deliberate current and immutable-source corruption fixtures under an
authorized test role, RLS/adversarial scope proof, planner/scale evidence, and
accepted signer trust plus promotion semantics.

## Migration

No database migration is required for isolated verification. Deploy the
M2-006 typed replay schema and matching projection artifact first, then deploy
the read-only rebuild binary. Do not deploy a promotion writer from this RFC.

Rollback is binary-only: remove the command and projection-engine rebuild
module. Existing immutable history, current projections, and outbox records are
unchanged.

## Alternatives

- **Delete and reconstruct live current rows:** rejected because migration
  `0015` intentionally forbids deleting v1 current Beliefs and no repair
  authority exists.
- **Durable scratch tables plus later promotion:** deferred because it adds
  workspace ownership, expiry, cleanup, authorization transfer, and stale-input
  races without being required for reconstruction proof.
- **Trust stored canonical bytes:** rejected because it would verify storage
  against itself instead of replaying typed immutable input.
- **Use the JSON replay manifest:** rejected because it is query-oriented and
  non-authoritative.
- **Reuse Event signing:** rejected because its domain, content, and signed-time
  rules are Event-specific.
- **Treat historical verification as current:** rejected because record time
  and world-valid time are distinct and an old revision must not replace
  current state.

## Unresolved questions

- Which accepted public or operator schema replaces the internal binary report?
- Which signer registry, key validity, rotation, revocation, and custody rules
  establish trusted operator identity?
- What exact authorization and audit contract permits a verified report to
  repair current projections?
- Should very large sites page under a frozen snapshot, export an isolated
  database, or stream to a bounded external report sink?
- How does the stronger Event-to-Claim-to-Belief rebuild compose with M1-008
  once its replay contract is formally complete?

## Decision

Pending review and approval by a non-conflicted maintainer. This Draft permits
an internal read-only feature candidate. It does not complete M2-007, release a
public report profile, establish signer Authority, or authorize promotion.
