# Exact native HUMAN source Claims

Status: bounded local implementation proposal, not E-05 acceptance or source
qualification. The original C-02/C-03/E-03/E-05 dependency and acceptance statuses
remain unchanged. See the [RFC](../../../docs/rfcs/proposed-native-human-source-claims.md)
and [task report](../../../docs/task-reports/E-05-human-source-claims.md).

## Consuming owner and authority

`HomewalkAdmissionStore::append_native_human_teaching_claim` is a separate
explicit operation taking the existing Import capability, original native
import ID, separately admitted assertion Event ID, existing world-memory
profile and actual installed `NativeImportOwner`. It does not alter the
original request key, wire, receipt, registry selection or REVIEW_PENDING phase.
No HTTP route, startup opt-in or reusable verification/permit helper is added.

Existing current Import controller authorization precedes protected lookup and
is repeated after waits and writes. A valid HUMAN signature alone does not
authorize the caller. The assertion's original one-entry HUMAN/Review admission,
immutable Actor, exact schema/integrity/current source-policy receipts and
canonical Event establish independent attribution. Temporary `proposed_by`
transaction scoping is internal canonical owner composition, never caller actor
selection or new Review authority. The operator scope is restored on both append
success and error before final checks; any transaction error rolls back.

## Exact source binding and existing state

The signed assertion must reference the original signed nested candidate:
session, package SHA-256, imported revision, batch Event and exact batch hash,
candidate ID and canonical original candidate bytes/hash, original external
subject, `normal_location`, identical canonical PLACE value, identical valid
interval and exact ordered Event/ordinal selections. Closed canonical decoding
does not rewrite nested bytes. Explicit HUMAN confidence is mandatory, finite
and in `[0,1]`; both signed zeros retain canonical Probability bits.

Only original CONFIRM_NEW OBJECT mappings are consumed. Reopen and compare the
actual existing external identity, signed mapping effect, complete canonical
hypothesis/resolution and original HUMAN reviewer. Deny SAME, REJECT,
UNRESOLVED, superseding/compensated/ambiguous lineage and merged/inactive
endpoints. Both the actual observed OBJECT and actual same-scope PLACE are
protected by canonical endpoint locks through commit and rechecked after waits.

Reopen original native documents, ancillary AR and every exact selected MCAP
reference. Charge every reread before I/O against the installed native budget,
independent of MODEL opt-in. The read-only evidence child requires existing exact
segment, selector index, Event association, scope/purpose and metadata after I/O;
it allocates no ID and never repairs missing rows. Existing normalization remains
the only normalization writer. The enclosing 30-second owner deadline and
existing 10-second evidence batch deadline, 512-selection, ordinal-below-256,
65,536-message and installed byte limits remain explicit. These bounds do not
qualify observations, models, geometry or clock accuracy.

## Canonical append and retry

Within the same READ COMMITTED transaction, append one independent canonical
HUMAN/PROPOSED Claim and only canonical DERIVED_FROM edges to the exact original
Event/ordinal references. Never invoke the mapping writer as a read-only check:
that writer can create a first MODEL Claim when MODEL opt-in is later installed.
No MODEL prior/Claim, identity mapping/Event, Belief, Support, projection, policy,
consent or authority is upgraded by this operation.

The immutable code-owned artifact is
[`native-human-source-claim-v1.json`](native-human-source-claim-v1.json), version
`engram.native-human-normal-location-claim/v1`. Metadata records exact source,
mapping and transformation identity using decimal integer strings, lowercase
hexadecimal bytes and IEEE-754 prior bits. Independent Node vectors, canonical
Rust encoding and the actual pure append builder cross-check exact artifact LF
bytes, StructuredValue bytes and distinct `+0`/`-0` append fingerprints.
Extreme integer vectors test encoding precision, not admission of out-of-bound
ordinals. Any artifact/encoding change requires a new immutable version.

IDs come from database UUIDv7 only inside the transaction. A scoped assertion
lock serializes retries. Existing Claims and complete canonical incoming/outgoing
lineage must match the reconstructed append content exactly; incomplete,
conflicting or duplicate assertion Claims refuse without repair. An error exposes
no orphan ID. A receipt is durable append evidence, not a current-use permit.
Every retry reopens originals and rechecks source, mapping, policy, grants and
consent. Consent serialization remains held through Claim commit.

No schema migration, backfill, generated binding or accepted migration changes.
Not calling this separate operation leaves the existing receiver unchanged;
retained append-only Claims are not deleted by opting out. Independent fixed
review, combined gates and campaign/device/source qualification remain separate.
