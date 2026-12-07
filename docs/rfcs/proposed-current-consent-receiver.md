# EMP-RFC proposed: transaction-owned current-consent receiver

- **Status:** Proposed, unreleased implementation draft under bounded campaign approval.
- **Authors:** Engram campaign implementation agents.
- **Created:** 2026-09-07.
- **Discussion:** Maintainer campaign review; no release or cross-repository acceptance.
- **Supersedes:** None.
- **Superseded by:** None.

## Summary

Add an opt-in, separately credentialed receiver for authenticated enrollment,
cumulative native records, exact revised-manifest bindings and terminal suspension.
The final use check runs inside the ordinary import effects transaction. Existing
EMP signatures, native consent semantics, ordinary source policy and original
historical receipt bytes remain unchanged.

## Motivation

C-02 explicitly assigns missing canonical contracts. E-03/E-17 require current
consent at protected use, which an offline corpus cannot establish. Native
Homewalk record/hash consistency does not delegate participant authority or prove
that the receiver has every withdrawal. This receiver implements the enforceable
Engram half of a concrete authenticated coverage and commit-ordering protocol;
actual upstream adoption and authority qualification remain NOT_RUN.

## Detailed design

The normative unreleased contract is the repository path
`specs/homewalk-demo/v1/current-consent-owner.md`. Installed startup keys bind the
exact profile, source purpose and receiving identity; they do not enroll anyone.
Signed enrollment retains the exact original corpus, all participant attestations
and verifier documents through existing canonical Event/EvidenceObject admission.
A signed coverage agreement binds the original manifest, imported revision,
complete participants, native scope and native-operation/Engram-purpose mapping.

Upstream must synchronously submit every in-scope withdrawal and await the
receiver's committed append identity before acknowledging that withdrawal. Later
manifest bindings remain in the same session journal with cumulative withdrawal
state. Original historical corpus bytes remain separately addressable. Terminal
SUSPEND preserves those native bytes and removes delegated use without fabricating
a native revocation or deletion request. There is no resume/reset operation.

Every writer and final effects check shares domain-separated session/enrollment
advisory locks. READ COMMITTED reads the latest head only after locking. A private
random hash-only ticket authorizes a narrowly scoped owner read inside the caller's
exact transaction/backend/actor/purpose/site/profile/session/revision/manifest /
request identity; it is neither a public constructor nor a use permit. Rust checks
the actual verified manifest and evaluates native consent against fresh database
time after waits and immediately around effects. A short pre-I/O check releases
its transaction before document reads; only the final check can guard effects.

## Compatibility

All changes are additive and opt-in. Existing admission/review operational
capabilities cannot enroll participant authority. No existing native receipt or
EMP wire hash changes; no generated EMP binding changes. Unsupported or absent
configuration fails closed. Homewalk must consume the final reviewed exact
Engram contract revision, not infer compatibility from local synthetic fixtures.

## Security, privacy, and safety

Migration 0036 creates a limited NOLOGIN receiver role without granting ordinary
app credentials membership. Forced RLS isolates the trusted receiver's site-wide
withdrawal view from caller-purpose filtering; ordinary import RLS is not widened.
The SECURITY DEFINER bridge is owned by the limited receiver, uses a fixed search
path, restores GUCs and denies forged or replayed tickets. Raw native records and
attestation bytes are sensitive inputs; errors and Debug output are value-free.

Signatures and complete retained source facts are necessary, not sufficient for
real legal/native delegation. Test keys and enrollment are explicitly synthetic.
No physical dispatch, new retention policy, training authorization, erasure claim,
automatic authority enrollment or deployment activation is introduced. Required
human scope is recorded in the campaign approval; missing empirical/native
evidence is not replaced by that approval.

## Validation and observability

The scoped report (`docs/task-reports/E-03-current-consent.md`) retains genuine
RED/GREEN outputs, source snapshots and exact command/head/elapsed-time/hash
receipts. Public PostgreSQL tests exercise actual signed source admission,
enrollment, revised manifests, withdrawal/outbox identity, suspension, callback
rollback, copied metadata, key expiry, role/RLS/ticket scope, replay and observed
lock ordering. Python independently computes command, raw-source and framed-head
fixtures. Head and outbox rows are append-only audit identities, never permits.
Root owns independent review and the combined fixed full/persistence gate.

## Migration

0036 is additive and unreleased; no production data backfill or real authority
enrollment is performed. Deployment must first qualify the receiving authority,
verifier, coverage protocol and source policy, then explicitly provision a separate
receiver credential. Absent those facts the native import owner stays disabled.
Rollback disables the opt-in owner; it does not delete or rewrite historical rows.
Production adoption needs reviewed migration and release evidence separately.

## Alternatives

- A caller-supplied Boolean or offline corpus completeness assertion cannot prove
  current consent and was rejected.
- A fabricated freshness TTL cannot establish delivery of all withdrawals.
- Granting ordinary app credentials broad consent-table RLS access would expose
  cross-purpose withdrawal material and was rejected.
- Reimplementing native policy in SQL would duplicate and risk changing the pinned
  revocation semantics; the bridge performs a locked read, with native Rust
  evaluation retained at the real effects owner.
- Independent per-manifest enrollment would let later revisions evade withdrawal;
  authenticated append-only bindings preserve the original authority instead.

## Unresolved questions

Actual Homewalk adoption of synchronous withdrawal ordering, legal/native authority
delegation, approved real source enrollment, deployment qualification and downstream
deletion execution remain NOT_RUN. Canonical campaign statuses are unchanged.
Maintainer review, a permanent RFC number, accepted release contract revision and
fixed integrated gate results are separate requirements, not self-certified here.

## Decision

Proposed only. The user approved bounded Engram implementation; this draft does
not claim a non-conflicted maintainer acceptance decision, native delegation,
protocol release, real-site deployment or campaign-task completion. Root retains
the independent review and final handoff obligations.
