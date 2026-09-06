# E-03 — private exact native document/member reader

Status: implemented and narrowly exercised internal prerequisite; **not complete
E-03 acceptance or native verification**. Based on signed `c68f6de`, including
the original five/nine-entry retained-source helper at `c6ed679`. The explicitly
assigned Engram-only slice maps to campaign C-02/E-03 and canonical
M1-004/005/006 evidence owners without promoting their task statuses.

## Interface and ownership

`evidence::native_documents::LocalNativeDocumentReader<Policy>` is crate-private.
It reuses `EvidenceAccessContext`, `EvidenceAccessPolicy`, canonical Event and
EvidenceObject admission, existing `LocalLocator`, and the installed `rustix`
descriptor API. No dependency, table, migration, generated contract, HTTP route,
source registry or mutable permission store is added.

- `from_manifest(exact_bytes, context, absolute_root, policy)` opens the trusted
  local root once. A closed `engram.local-native-documents/v1` JSON manifest
  requires `root_id`, `tenant_id`, `site_id`, `actor_id`, `purpose`, explicit
  `maximum_document_bytes`, and `entries` containing only `evidence_id` and
  `relative_path`. UUIDs must be v7 and scope must exactly match the authenticated
  context. The manifest is an operator locator allowlist, not source authority.
- `read_in_transaction(tx, context, document, exact_source_event_wire)` returns
  opaque `VerifiedNativeDocumentBytes` with exact bytes, SHA-256, byte count,
  original signed source selection and native document role getters.
- `read_member_in_transaction(tx, context, member, exact_source_event_wire)`
  shares the same whole-object primitive and returns distinct
  `VerifiedNativeMemberBytes`, retaining the original opaque manifest artifact ID
  instead of inventing a document role. IDs are not trimmed or interpreted.

Manifest bytes are bounded to 1 MiB and entries to 4,096; document bytes have an
explicit operator limit no greater than 256 MiB. ARCHIVE independently enforces
the pinned native 64 MiB ceiling. This is a resource/profile limit, not evidence
of package verification. Root's composing native owner must bound aggregate
bytes and elapsed time across all ten documents and any members.

Only complete unencrypted DOCUMENT EvidenceObjects are accepted. MCAP, channel,
message/time/frame/region/transcript/metadata selectors are rejected rather than
confusing container bytes with native JSON or ZIP member bytes. The selected
ordinal, Event ID, exact retained Event bytes and original full schema receipt,
canonical Event columns and EvidenceObject identity/hash/size/privacy/source/
retention/URI/MIME must agree. Event bytes and historical receipt profiles are
never normalized, rewritten or adopted by this read.

The actual transaction must be READ COMMITTED and match tenant/site/actor/
purpose. Current lookup/privacy/locator policy and relational visibility are
checked before file I/O and again after it. Every path component is opened
relative to held directory descriptors with NOFOLLOW; the leaf is nonblocking
and must be a regular file of the exact expected size and SHA-256. Caller URLs
or paths are never used. Failures and Debug output exclude bytes, IDs, paths and
credentials.

The reader is **not** the current signed-source authority: its composing caller
must obtain the exact wire from `RetainedReviews`/the existing retained admission
owner and preserve that owner's current integrity/source-policy/immutable-role/
producer checks before any later effect. A byte result is not qualification or
a permit. Native format, seal/tree/receipt hash domains, consent, membership,
PUBLIC_OBSERVED provenance and spatial JSON interpretation remain native-owner
work; Claim/projection and COMPLETE imports remain separate downstream work.

## Observed evidence and limitations

Real disposable PostgreSQL tests append signed DOCUMENT Events through
`SiteEventLedger`, then read actual temporary files through the assigned private
interface. The positive checks exact document and member bytes and unchanged
Event/EvidenceObject/Claim counts `(1, 1, 0)`. Negative cases cover changed
hash/size/ordinal/wire, non-whole selectors, actor/transaction scope, restrictive
isolation, deny-before-missing-file I/O, changed/missing content, leaf and parent
symlinks, directories, operator limits, and the independent archive ceiling.

A third test commits an actual restrictive RLS visibility change after file I/O
while the policy port still returns allow. The reader returns NotFound; restoring
visibility in the same READ COMMITTED transaction returns the original bytes.
The independent current-policy-after-read case returns PolicyDenied. These are
synthetic reader-owner tests, not native Homewalk executions or retention-policy
deployment changes.

The opaque member-ID regression failed at runtime with InvalidReference before
removing an over-strict trim check (0.09 s), then passed. Earlier absent-interface
compiler errors, one fixture API/struct syntax setup error and initial Clippy
style findings are retained but are not presented as behavioral RED evidence.
The config seam passes one test; three PostgreSQL/file scenarios pass. Final
checkpoint command streams and exact SHA-256/byte counts are in
`/tmp/engram-native-document-evidence.Vig2XO/README.md`.

`just fmt` and changed-shell ShellCheck pass. The known unrelated source-v2 API
formatter hunk was restored exactly because root's newer checkpoint owns that
API/manifest refresh. Narrow all-target Hub Clippy currently fails because this
private reader has no production consumer yet; it is not made public or hidden
behind a lint suppression to manufacture a pass. Root must compose the actual
native owner and rerun Clippy, fixed `just lint`, `just test` and persistence.
Those full integrated gates and independent reader review are **NOT_RUN here**.

Primary-source routing research is retained at
`/tmp/engram-native-document-research.XrCIha/findings.md`. Native archive bounds
were read directly at Homewalk `fceb11b0879f276d4a7094dfaada74a9c7df1810`:
[`package-seal.schema.json`](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/package-seal.schema.json)
and [`package-verification.schema.json`](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/schemas/package-verification.schema.json).
No native implementation, fixtures or third-party code were copied. Existing
Homewalk source pins, legacy fixture v4, Skill hash domains and protocol bytes
remain unchanged. No model/clock/frame/identity qualification is fabricated.
