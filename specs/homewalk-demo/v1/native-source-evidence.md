# Native source evidence metadata — local draft

This additive draft implements the evidence-retrieval part of the user-assigned
E-07/E-15 consumer work. It is not a released EMP contract or completion of either
campaign task. The canonical HTTP shape is `api/openapi.yaml`, operation
`getNativeImportSourceEvidence`.

## Public read

`GET /v1/homewalk/imports/{import_id}/evidence/{event_id}/{reference_ordinal}`
selects one exact retained source reference. UUIDs use the existing strict UUIDv7
path representation; the ordinal is canonical decimal 0 through 255. The caller
does not choose an EvidenceID, locator, policy, time cut, tenant or site. A source
Event/ordinal from a measurement explanation is a candidate selector, not access
permission. The server must prove its membership anew on every read.

Both `X-Engram-Memory-Capability` and `X-Engram-Evidence-Capability` are required
before semantic path/body parsing. The native evidence gate is independently
installed with `ENGRAM_LOCAL_NATIVE_EVIDENCE_CAPABILITY` alongside the native
owner. Absence leaves the operation denied. This does not change the separate
generic evidence backend's configuration or reuse its server-only Hub credential.
The operational HTTP gates do not replace the installed MemoryRead subject,
source policy, evidence policy, exact original-byte checks or current consent.

Reject queries, Content-Encoding and nonempty bodies. Body intake has the existing
two-second bound. Owner work has a 30-second bound including mutex queueing.
Success and refusal use `Cache-Control: no-store` and vary on both capability
headers. Return a whole generic refusal on any failed final check; do not disclose
partial metadata or upstream errors.

## Owner composition

The dedicated `consume_current_native_evidence` operation accepts exactly one
import candidate and a `NativeEvidenceSelection` for that import. It follows the
existing native current-read ordering: current grant and installed scope,
receiver-bound preparation, consent/source/catalog rechecks, final grant and
policy checks, commit, then buffered return. No permission witness, transaction,
stream or detached work escapes.

During preparation the importer already reads declared native members, verifies
their exact signed Event references through the installed read-only MCAP catalog,
and compares EvidenceID, content digest and byte count against the verified
original member. Retain only the requested result from that existing verification.
Require the selector in the signed native source assertion and in retained
candidate source support. A correlated measurement has exactly its candidate's
source selectors under the existing measurement-input contract; it introduces
no additional admissible selector. Raw measurement presence alone is not proof
of membership, correlation or qualification. Unknown, cross-import or non-MCAP
selections refuse. A nearby topic, another available ordinal or an inferred
evidence root is never a substitute.

Retain a bounded projection privately through preparation and release it only
after the existing final checks. Do not add file or Hub I/O to
`consume_current_native_read`'s trusted callback. No catalog indexing, binding
repair, canonical observation, Entity, Claim, Belief or Authority writes occur.
The dedicated read error distinguishes resource limits from admission refusal;
existing admission error semantics remain unchanged.

## Response meaning and limits

The closed response carries the import, exact Event and signed ordinal, EvidenceID,
source Event wire digest, file digest/byte count, request/source-policy digests,
trusted check time, privacy class, exact topic, signed time/frame bounds, and
selected message coordinates. Wire hashes and file hashes remain distinct.
Unsigned 64-bit coordinates are decimal strings. Null selector bounds preserve
absence; never synthesize an interval or normalize a point selection.

Return at most 256 message metadata records, a 4096-byte UTF-8 topic and 1 MiB
whole JSON. Exceeding a limit refuses with 413, without truncation. Locators,
arbitrary sensor metadata, raw evidence bytes, credentials and private configuration
are excluded. `canonical_observations_available` and `semantic_media_decoded` are
always false. These records describe exact selection; they do not display decoded
image, video, depth or audio and do not establish positive qualification.

## Required acceptance

Use actual retained synthetic MCAP through the configured native owner, public
Inspector HTTP and fresh public client processes. Check exact source correlation,
independent capabilities, strict input/response bounds, read-only catalog operation,
unknown/cross-import/non-MCAP selection, missing/changed source bytes, catalog and
policy changes, and withdrawal before and during consumption. No failed check may
return buffered evidence metadata. Preserve existing canonical/import inventories.
Run the affected narrow checks and repository fmt/lint/test plus explicit persistence
as applicable, retain raw receipts and source provenance, and obtain independent
review before delivery. Synthetic evidence is not real Homewalk capture acceptance.

The Homewalk producer bridge remains owned by the Codex on the other laptop.
This operation does not resolve decoded-media acceptance, positive source/model
qualification, the broader R1 cold real-capture journey or the MinIO security gate.
