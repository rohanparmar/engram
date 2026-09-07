# Ancillary native observed-anchor consistency

Status: unreleased Engram-owned C-02/E-04 receiver clarification, approved as a
bounded implementation objective. This adds no wire fields, native document role,
session-manifest role, policy grant or protocol release. Original campaign statuses,
source baselines and the selected-member invariant are unchanged.

## Original source boundary

Homewalk remains pinned to `fceb11b0879f276d4a7094dfaada74a9c7df1810`.
Its [package layout](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/crates/homewalk-package/src/layout.rs#L19)
has generic ARTIFACT entries identified by original raw hash, size and
content-addressed path. The
[session schema](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/session-manifest.schema.json#L134)
does not assign an AR role; this profile does not invent a diagnostic role.
The [AR schema](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/ar-anchor-artifact.schema.json#L6)
already carries its own artifact/session identity, parent artifact/raw hash,
artifact-local anchor ID and native kind. Native self-hashes are distinct from
original-byte hashes. The
[spatial validator](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/spatial_artifact_contract.py#L409)
does not open the named capture bytes; intrinsic consistency is not that proof.

These pinned private sources were inspected, not vendored. All added vectors are
independently generated Engram synthetic data, not copied native examples or
observed Homewalk/device outputs.

## Implemented pure Rust seam

The existing [material verifier](native-material.md) retains its fully checked
PackageIndex only after all archive/member/tree/receipt/manifest/access consistency
checks succeed. Its `check_members` function is unchanged: selected import members
must still be genuine manifest artifacts. There is no public index-wide permission
or accessor added to the material result.

`NativeMaterialConsistency::bind_ar_anchor_consistency` accepts original AR bytes,
an exact existing `HomewalkSourceSelection`, an exact native anchor ID, a declared
`HomewalkObservedIdentityKind` and a receiving byte budget. It checks:

1. Nonzero receiving budget and original size within both that budget and the
   material verifier's retained archive decoded-byte ceiling before parsing.
2. Existing closed native AR syntax, intrinsic invariants and native self-hash;
   exact AR session equality with the checked session manifest.
3. A unique generic ARTIFACT with the same artifact ID in the checked index;
   exact original raw SHA-256 and original byte count. A valid recomputed self-hash
   or alternate JSON whitespace cannot substitute for the indexed original bytes.
4. Exact Event/optional ordinal selection equality with an existing verified
   import member. The AR parent artifact ID and raw content hash must equal that
   member's manifest artifact ID and original raw hash; the material verifier
   already correlated those facts with actual selected bytes and manifest data.
5. APPLICABLE AR and index entries; native AR privacy no lower than its parent or
   session, and index privacy no lower than the AR. Native privacy ordering is not
   an Engram evidence-policy conversion.
6. Exact native anchor ID and kind. OBJECT accepts only native OBJECT.
   OBSERVED_ANCHOR preserves the actual native kind, including BODY and UNKNOWN.
   No label, confidence or candidate identifier creates an Entity or Person.

The private-field `NativeObservedAnchorConsistency<'a>` borrows the verified
material and exposes only immutable bound facts: material, decoded AR artifact,
indexed member, selected parent, exact anchor and declared observed kind. It has
redacted Debug and cannot be deserialized or detached from the material lifetime.
Errors contain fixed variants, not source payloads. Explicit getters contain
sensitive facts and must not be logged as unrestricted data. Each invocation is
bounded; the owner must additionally bound and charge repeated aggregate work.

## Required composition: not implemented by this pure seam

The initial SUBJECT receiver profile requires exactly two declared observed
sources: a separately admitted original whole AR DOCUMENT and a genuine selected
manifest CAPTURE parent. Determine roles by actual verified content/membership,
never ordinal position, path spelling or caller flags. Both sources and the
declaration must remain in the import's retained source set. The parent must be
the exact selection shared by candidate and import; AR is not inserted into the
import member list or counted as an extra independent capture root.

The Hub owner must independently reopen/authenticate the original AR and actual
parent, preserve the signed Event/ordinal identities, and correlate declaration
session/package/revision/batch Event/payload hash/candidate hash/SUBJECT slot to
the exact anchor ID and supported native kind. The pure Rust API proves neither
CAPTURE admission nor that candidate/declaration correlation. Whole DOCUMENT
bytes must never be treated as an MCAP selector: actual MCAP opening and signed
catalog lookup remain a separate prerequisite.

The owner must recheck evidence visibility, retention, configured operation and
purpose, complete current native consent and current authority before/after I/O
and at transaction commit, including lock waits. Historical EXPORT consistency,
package membership and a live enrollment are not individual permission grants.
Native and Engram privacy classes need an explicitly approved receiving policy;
an uncovered mapping denies use. Source withdrawals must roll back all effects.

Native anchor IDs are artifact-local. Persist or reconstruct exact origin lineage
and reject unreviewed reuse from a different artifact; equal labels or local IDs
across artifacts are not identity continuity. These facts do not qualify geometry,
allocate entities, accept Claims, project Beliefs or dispatch actions.

## Evidence and compatibility

The new `fixtures/native-observed-binding.json` contains 19 independent synthetic
vectors; its generator rebuilds original archives, index/tree/hash domains and
receipts where necessary. Public Rust tests exercise the actual material verifier
then this seam. The independent Python oracle checks original bytes, rebuilt
archive/tree identities and relationship verdicts. Existing fixtures are preserved.

The [task report](../../../docs/task-reports/E-04-native-observed-binding.md)
records exact local commands, genuine RED/GREEN evidence and unrun composition.
Homewalk must consume the eventual reviewed Engram revision and canonical
`manifest.json` identities including this profile; the integration owner publishes
that exact lock. This branch does not update the prior handoff or claim Swift,
Homewalk/device, cross-repository or full E-04 campaign acceptance.
