# EMP-RFC proposed: Separate local HUMAN assertion receiver

- **Status:** Proposed / DRAFT_NOT_RELEASED
- **Authors:** Engram campaign implementation agent
- **Created:** 2026-09-08
- **Discussion:** `task/E-02-human-assertion-admission`
- **Supersedes:** None
- **Superseded by:** None

## Summary

Add an explicitly constructed one-entry HUMAN assertion receiver and separately
mounted HTTP route. Preserve every original Event/teaching descriptor, registry,
source policy, capability kind, native import route and admission receipt.

## Motivation

Original E-02 (`docs/campaigns/persistent-memory/sources/DEMO_TASKS.jsonl`, row 7)
requires exact signed source identities and current scoped admission. C-02 assigns
the contract creation; E-05 distinguishes attributed HUMAN teaching from MODEL
output. The prior [assertion RFC](proposed-human-teaching-assertion.md) explicitly
provided registration without a receiving owner. A valid payload is not HUMAN
authentication, qualification or accepted memory.

## Detailed design

The receiving contract (`specs/homewalk-demo/v1/human-teaching-admission.md`)
and OpenAPI (`api/homewalk-human-teaching-v1.openapi.yaml`) define exact names,
scope, header/body limits, role ceiling, receipts and failure behavior. One typed
receiver selects descriptor 14's separate registration; the existing private
append transaction uses a closed profile discriminator. No duplicate write path,
caller-supplied authority Boolean or probabilistic default is introduced.

## Compatibility

No proto generation, descriptor allocation, migration or old decoder widening.
Existing five/nine-entry source profiles and eight routes retain their behavior.
Original teaching is not accepted as the new assertion and is never automatically
wrapped, normalized or re-signed. Only the new profile maps canonical Event-ID
content collision to its explicit Conflict response.

## Security, privacy, and safety

The actual HUMAN signs the complete new Event. The receiver binds exact source,
current REVIEW grant and installed policy; authorization precedes body polling
and is rechecked inside the shared effects transaction after blocking writes.
Nested teaching Scope cannot escape the trusted tenant/site/purpose/privacy or
introduce robot identity. No protected original is read, no model proposal is
promoted, and no Claim, Belief, consent or physical effect is authorized. Token
values remain absent from URLs, logs and receipts. The recorded blanket approval
and coordinator's explicit bounded assignment cover this implementation, not a
protocol release, policy activation or empirical/remote acceptance.

## Validation and observability

Public real-PostgreSQL and HTTP tests retain genuine RED/GREEN for exact admission,
nested scope binding, explicit mounting and immutable identity conflict. Failure
tests exercise HUMAN signature/source roles, malformed payloads, current grant
revocation/expiry, body ordering/limits, rollback and original-route compatibility.
Receipts/errors reuse existing redacted conventions. Exact logs and limitations
are recorded in the task report; no synthetic run is labeled native qualification.

## Migration

Construct and mount explicitly with an independently supplied exact local profile
and source policy. No installed append-once policy is rewritten. An incompatible
policy remains unavailable, requiring the future policy-owner workflow. Rollback
unmounts the new route and leaves immutable Events/history intact. No production
activation, support-window or Homewalk adoption claim is made.

## Alternatives

Widening old source registries changes historical receipt identity. Adding a
Boolean to the old HTTP route hides receiving-version selection. Reimplementing
Event append duplicates authorization/idempotency logic. Mutating installed policy
would violate the accepted append-once source-policy contract. None is required.

## Unresolved questions

Native candidate/evidence correlation, current consent at protected use, reviewed
identity, canonical Claim/Edge qualification and projection remain separate owners.
New HTTP composition is not automatic startup deployment. The integrated revision,
independent reviews, root full gates, Homewalk/Swift adoption and qualification
evidence must be attached before their own acceptance claims.

## Decision

Not independently accepted or released. Maintainer review and integrated delivery
remain separate from this author-lane implementation. Canonical statuses unchanged.
