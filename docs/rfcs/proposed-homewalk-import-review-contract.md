# C-02 Homewalk import/review contract

- Status: unreleased implementation draft under the approved bounded campaign.
- Scope: new import/review command schemas and compatibility fixtures only.
- Human gate: maintainer campaign approval (`docs/campaigns/persistent-memory/APPROVALS.md`), 2026-09-05.
- Canonical source: `proto/engram/v1/homewalk_demo.proto`.
- Full contract and limitations: `specs/homewalk-demo/v1/README.md`.

## Trusted native installation continuation

The approved bounded C-02 continuation defines the separately named
`engram.homewalk-native-installation/v1` trusted-startup descriptor; its full
profile is `specs/homewalk-demo/v1/native-installation.md`. Neither original
`verifier_artifact` nor `export_policy` is reinterpreted as JSON. Their exact
opaque retained bytes and complete references are checked independently of the
descriptor's exact identity. Closed native HMAC and signed-export-with-native-
authentication-not-configured modes stay distinct. Descriptor and explicit
per-artifact receiving bounds are 16 KiB and at most 64 MiB respectively.

Actual SERVICE/BRIDGE provenance is derived only from retained admission, not a
caller Boolean or the installation actor list. Default configuration is absent;
immutable startup replacement requires quiescing the old owner and resolving
durable transaction outcomes. No HTTP installation, hot reload, native executable
execution, export-policy body interpretation, current consent, qualification,
real-site activation or cross-repository acceptance is conferred. Authentic
artifact bodies/semantics and actual native execution remain missing inputs.
Canonical protocols, original source/baseline hashes and statuses are unchanged.

## Decision

Keep protobuf authoritative and project binary messages through the separately
named HTTP contract. Do not create a parallel JSON Event, Claim, evidence or
Skill IR schema. Existing exact-wire append and accepted EMP-RFC 0003 remain
unchanged. The new import/review profile is closed, bounded and explicitly
versioned; its serializer restriction does not alter legacy opaque Event relay.
Exact request digests are domain-separated SHA-256, independent of Event BLAKE3,
source-package SHA-256 and existing procedure/projection hash suites.

Retain source Homewalk IDs unchanged. Select evidence by admitted Event ID and
signed ordinal. Typed HUMAN review binds exact candidate/batch/source/revision
and explicit unresolved outcomes; shape validation never confers source trust,
identity resolution, truth, consent or action Authority.

## Compatibility and rejected alternatives

Append descriptor baseline 8; preserve baselines 1–7, old Event registrations,
existing services, generated tool versions and golden Event bytes. Regenerate
Rust, Python, C++ and TypeScript from canonical proto. Compare breaking behavior
against the immutable pre-change revision, not a self-selected new baseline.

Rejected: ad-hoc JSON as a competing domain schema; silent protobuf unknown-field
dropping; source labels converted into UUIDs; caller scope treated as authority;
in-memory digest comparison presented as durable idempotency; fixture responses
presented as implemented HTTP import or actual Swift interoperability.

## Delivery boundary

This draft does not freeze all of C-02, C-03, canonical milestone acceptance or
EMP release policy. Remaining operation families, source admission, durable
stages and Homewalk runtime evidence are separately listed in the
C-02 report (`docs/task-reports/C-02.md`). The maintainer's approval is recorded;
no repeated human-approval request is introduced by this staged implementation.

## Additive operation-contract continuation

Under the same recorded maintainer approval, `homewalk_operations.proto` adds
world/compilation, episode, procedure lifecycle/applicability, MODEL candidate
batch and separately versioned simulator message families. Descriptor baseline 9
preserves 1–8. `api/homewalk-operations-v1.openapi.yaml` projects binary operation
arms with independently assigned capability headers; no route is activated here.

The restricted map-free profile reuses canonical Scope, exact nanosecond time,
ScalarValue and Belief, forbidding their Struct escape fields only in this new
profile. Source age must bind the read snapshot; content identity never implies
source qualification. Runtime procedure/binding identity remains the existing
engram-skill BLAKE3 recipe, not a newly invented protobuf/JSON equivalence.
Compiled output has an explicitly new SHA-256 exact-content profile; existing
compiler outputs and fixture-v4 dispatch/digests remain unchanged.

Receipt/reply consumers check shape, source/request membership and digests;
they do not verify server authenticity, persisted effects, current policy or
actual review/validation. Procedure body registration, qualified profiles and
simulator execution are separate owner implementations, not hidden in artifact
references. Source observations and evaluator success remain distinct.

Review added an exact request digest to procedure mutation replies. The critical
profile therefore advances to `engram.homewalk-operations/v2` and descriptor 10,
explicitly rejecting unreleased v1 while preserving its baseline 9 bytes. The
separate simulator adapter and import/review versions remain v1. The exact-wire
operation identity recipe includes the version string; its hash-domain label
does not change. World correlation enforces half-open validity in both snapshots.

## Native verification and explicit assessment continuation

Under the same maintainer approval, descriptor 11 adds source-verification and
MODEL assessment assertions plus a separate import v2 wrapper. It preserves
all older descriptors, source registrations and v1 commands. Native manifest
self-hash, exact member hash, archive hash, logical root, Merkle roots and
framed receipt hashes remain separate. Direct native package verification at
the pinned Homewalk revision does not rebuild its hash tree; full verification
requires the separate tree owner and a successful receipt status. Exact source
links and the normative profile are in the C-02 contract README.

MODEL confidence and normalized identity probabilities are explicit, not derived
from observation uncertainty or HUMAN confirmation. Registered ModelId and
calibration proof remain owner checks. These pure consumer additions do not
register new Event sources, activate import v2 transport, mint qualification or
change native Homewalk code. Runtime owner integration remains E-02/E-03/E-04/E-05
work; local vectors cannot establish cross-repository acceptance.

## Retained native tree document serialization

The approved bounded C-02 continuation creates the missing, explicitly Engram-owned
`engram.homewalk-tree-verification-document/v1` serialization for document role 7.
The pinned native source defines a Rust verification receipt but no JSON serializer
for that receipt or generic member/range materialization table. The new closed
[document profile](https://github.com/rohanparmar/engram/blob/2da55685a20334a029a354163055267754e7b4d1/specs/homewalk-demo/v1/native-tree-verification.md)
retains all original non-leaf BuildRequest metadata, exhaustive original member
range bindings, a complete native success receipt and three explicitly named
final-payload profiles. Its schema does not compete with canonical Event/evidence
types. Original source documents remain retained exactly.

Existing `homewalk-fceb11b-native-verification/v1` continues to mean an actual
producer assertion of successful native verification. Independent Engram tree
consistency supplements that assertion and does not witness native execution,
authorize a source, qualify observations or establish cross-repository acceptance.
No protobuf, registry, route, v1/v2 Event/request/receipt bytes or native digest
recipe is changed. Unsupported non-retained transformations remain implementation
work, not campaign completion via a narrowed receiver. Trusted receiving budgets
and a depth ceiling of 64 are explicit additive Engram profile decisions, not
recovered native format limits or weakened privacy/retention rules.

## Retained consent corpus auxiliary input

The approved bounded C-02 continuation adds the separately named closed
`engram.homewalk-consent-corpus/v1` (profile:
`specs/homewalk-demo/v1/native-consent-corpus.md`)
envelope for exact native participant, consent and revocation records. It does
not replace any of the ten native document roles. The pure receiver validates
all original record fields and native hash relationships, then recomputes the
per-request historical receipt. Neither a valid corpus nor that receipt is
current consent Authority. Trusted completeness, identity, freshness and
commit-time reevaluation remain Hub owner obligations; no capability token or
caller-qualified Boolean fills them. Native consent/retention rules, canonical
Event/protobuf bytes and task acceptance statuses do not change.

## Correlated import-v2 receipts

The approved additive C-02 continuation reuses `HomewalkImportReceipt` without
changing a protobuf field or descriptor. Its explicit v2 profile uses
`engram.homewalk-import/v2` and SHA-256 of
`ENGRAM\0HOMEWALK_IMPORT_RECEIPT\0V2\0` followed by the closed receipt bytes
with `receipt_sha256` omitted. The returned request digest binds the entire
verified-import wrapper, not its nested v1 request. Exact caller Scope, archive
hash, ordered effect identities, mapping/review membership and COMPLETE checks
retain the existing bounded receipt shape. Separate Rust/Python entry points
reject v1; the v1 entry points retain their exact version/domain behavior.

This is consumer correlation, not proof of a journal commit, native verification,
current authorization or qualified projection. The Hub v2 route/journal owner
must establish and persist each effect before declaring its stage. No existing
v1 key, digest, payload bytes or signed Event is upgraded or reconstructed.

## Native seal and actual package-verification consumer

The same approved C-02 continuation adds the unreleased
`engram.homewalk-package-receipts/v1` receiving profile, documented in
`specs/homewalk-demo/v1/native-package-receipts.md`. Roles 4 and 5 retain the
original native `1.0.0` objects, not a convenient JSON reconstruction of an
Engram Event. A closed machine schema and independent Python oracle accompany
the opaque Rust consumer over actual complete archive/index/full-tree results.
All native framed hashes and copied metadata are checked separately; a new
tree archive-identity getter prevents mixing proof inputs. The receiving
document ceiling is explicitly 1 MiB per receipt.

Native HMAC matching uses exact algorithm/key identity and the caller-supplied
algorithm secret, with no secret in the wire schema or result. That pure
interface is not server configuration: the receiving Hub must resolve the
key's current scoped authority and independently approve unsigned-export
policy. `NotConfigured` and `HmacMatched` cannot confer consent, Ed25519
admission, native execution, publication durability or import completion.
Original working-directory recovery inputs remain producer provenance.
The source-native byte/count limits and every original source/task status
remain unchanged; full campaign acceptance is not reduced to this slice.

## Native per-request consent and export document families

The approved bounded C-02 continuation explicitly binds document roles 9 and 10
to the original pinned `consent_records_contract.py::evaluate_request` and
`privacy_contract.py::authorize_access` outputs, both with operation EXPORT.
The receiving profile `specs/homewalk-demo/v1/native-access-receipts.md`
and two closed machine schemas preserve native fields, version and canonical
hash recipes. This creates the missing consumer contracts; it does not treat
the original INTERFACES checklist as a previously finalized machine schema.

Opaque historical results prove intrinsic consistency only. Complete current
consent/revocation authority, actual underlying records, manifest privacy and
trusted export capability binding remain mandatory real-owner work. No caller
receipt boolean or label grants admission or permission. The 1 MiB receiving
ceiling and RFC3339 representation restriction are explicit additive profile
decisions, not claims about upstream file limits or weakened retention rules.
No EMP/Event schema, native producer output, source policy, import digest or
canonical task status changes. Homewalk execution and joint acceptance remain
not run; the published handoff is not silently advanced by this prerequisite.
