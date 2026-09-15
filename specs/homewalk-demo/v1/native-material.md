# Supplied native material composition

Status: unreleased Engram-owned E-03 composition prerequisite. This pure consumer
does not establish native execution, source admission or current permission.
It implements the bounded correlation seam beneath the
[reviewed-import proposal](../../../docs/rfcs/proposed-homewalk-import-review-contract.md)
using the existing closed `engram.homewalk-source-verification/v1` assertion.
Original native families remain pinned to Homewalk
`fceb11b0879f276d4a7094dfaada74a9c7df1810`; original schemas, source baselines,
canonical campaign statuses and `HOMEWALK_HANDOFF.json` are unchanged.

## API and ownership

`engram_core::homewalk_native_material::verify_native_material(inputs, limits)`
accepts an original assertion wire, exactly ten original document byte slices in
role order, complete selected original member bytes in assertion member order,
an auxiliary original consent corpus, and explicit native seal authentication
input. It performs no I/O, source resolution, journal read or database mutation.
Repeated selected bytes are separate charged inputs, not independent evidence.

The opaque owned `NativeMaterialConsistency` exposes immutable `assertion()`,
`manifest()`, `historical_request()`, `assertion_sha256()`, `corpus_sha256()` and
`authentication()` facts. The assertion remains a producer assertion: its source,
verifier and export artifact identities are not authenticated by this API.
The historical request preserves role 9's exact original planned and commit
timestamps. No receiving wall clock is substituted into that historical receipt.

There is no public constructor, `Deserialize`, permission conversion, qualification,
Claim, COMPLETE import result or reusable authorization token. Default `Debug`
is redacted; errors contain only fixed variants. Explicit getters contain
sensitive source data and must not be logged as unrestricted payloads.

## Correlations performed

1. Check receiving budgets before parsing and decode the entire closed assertion.
   Match every role's exact raw SHA-256 and byte count, not just JSON identities.
2. Decode the actual archive and require original role 3 bytes to equal its
   checked index and original role 2 bytes to equal `manifest/session.json`.
   Validate the full native manifest and role 8 validation receipt against the
   immutable compiled native schema/input pins. Correlate native session IDs.
3. Require every imported member to name an actual manifest artifact. For its
   `EVIDENCE_LOG` role, the manifest's exact digest selects the unique canonical
   `evidence/streams/<sha256>.mcap` member. Require indexed `EVIDENCE_LOG` kind
   and its native-required null artifact ID. Other roles retain the unique
   explicit artifact-ID lookup; a generic artifact containing equal bytes is
   never a fallback for a missing stream. Correlate complete supplied bytes,
   actual hash/count, native manifest hash/count and non-downgraded index privacy.
   An index-only artifact, including the synthetic standalone AR anchor, returns
   `NotManifestArtifact`; it is not promoted to a manifest artifact identity.
4. Run the existing complete native tree consumer against all actual decoded
   archive members and the actual checked index. Preserve all applicable native
   leaf classes, selections, repeated-byte work accounting and complete-tree
   semantics. This adds no unconditional exactly-seven-leaf restriction.
5. Correlate all assertion native hash domains: raw archive, native manifest and
   index self-hashes, framed logical root, content/final Merkle roots, tree identity,
   and native seal/package-verification receipt identities. Run the existing
   package receipt verifier with the supplied HMAC or explicit unsigned input.
   Correlate its actual authentication consistency with the asserted enum.
6. Validate the full auxiliary historical consent corpus; require exact manifest
   participant and session/site scope. Reconstruct the complete role 9 EXPORT
   request, including purpose, zone, plan/commit times and all participants.
   Reevaluate the original corpus and compare the complete resulting native
   receipt hash, including aliases and selected consent-record hashes.
7. Correlate role 10 with the entire canonical native manifest privacy label,
   corpus tenant/site and exact role 9 purpose/commit timestamp. Require applicable,
   granted, purpose-allowed and historically unexpired privacy metadata. A valid
   intrinsic receipt from a different scope or label is insufficient.

The privacy label's consent receipt hash is not invented as an equality to one
chosen operation in a potentially multi-participant corpus. It remains original
provenance requiring the owner's appropriate trust/selection checks.

## Receiving limits

`NativeMaterialLimits` supplies total original input bytes, per-document bytes,
corpus bytes, native archive limits and native tree limits. Checked addition
charges assertion, all ten documents, every selected original (including repeats)
and corpus before any parse; overflow or excess returns `ResourceLimit`.

The assertion's existing 1 MiB and 256-member receiving limits, each seal,
package-verification, consent and export receipt's independent 1 MiB ceiling,
and the corpus's independent 64 MiB ceiling cannot be expanded by caller budgets.
Native archive/decoded-member and tree node/depth/selection budgets are enforced
by their existing consumers. Their resource errors remain typed `ResourceLimit`.
Other manifest/tree documents retain their existing caller-owned bounds; this
composition does not silently replace them with receipt-family limits.

## Evidence and remaining owner requirements

`fixtures/native-material.json` is an Engram-authored independent Python oracle
over the coherent synthetic `native-composition.json`, not shipping Homewalk
output. It supplies exact source-verification wires and independently rebuilt
second-scope controls. Public Rust tests call this production composition API,
including rehashed mixed original documents, full digest-domain mismatches,
non-manifest imports, HMAC/unsigned controls and rebuilt privacy failures.
No test-side inequality is claimed as production rejection.

The native-layout regression retains only the EVIDENCE_LOG MCAP entry with a
null index artifact ID. The manifest still supplies the authoritative selected
artifact ID. The older synthetic composition also duplicates the MCAP as a
generic ARTIFACT; this hid the incorrect artifact-ID-only lookup. Those older
fixture bytes are retained as a compatibility control. The correction follows
the already pinned native index layout and introduces no source-format alias,
new identity, qualification or consent decision.

The manifest-to-index privacy boundary has a separate fully rehashed package
pair: the selected original MCAP and manifest artifact remain RESTRICTED, while
an intrinsically valid CONFIDENTIAL package default permits either a RESTRICTED
indexed EVIDENCE_LOG member (accepted control) or CONFIDENTIAL stream member (typed
`MemberMismatch`). Original archive/index/tree/package receipt hashes are rebuilt
independently. Removing only the production privacy comparison makes the latter
reach an erroneous `Ok`; the guard is restored unchanged before final checks.

The Hub must still resolve exact retained signed source slices; authenticate
source/native verifier/export artifact provenance and native execution; enforce
admission, visibility and RLS; establish complete fresh current consent; use its
own trusted current time; and recheck after I/O in the transaction before effects.
Transform/model/scene/evidence qualification and staged reviewed import acceptance
remain independent requirements. These local fixtures prove no cross-repository
acceptance. Consume the eventual reviewed implementation revision and exact
`manifest.json` file identities; this document publishes no protocol release.
