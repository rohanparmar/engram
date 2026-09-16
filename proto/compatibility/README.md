# EMP draft compatibility evidence

This directory stores immutable evidence for the prose-derived bootstrap schema.
It does not contain a last-released descriptor because no EMP version has been
released and the original machine-contract bundle is absent.

## Append-only draft baselines

`draft-baselines/manifest.jsonl` is an append-only sequence. Each line names a
sequence-addressed descriptor, its SHA-256 receipt, the canonical source-tree
hash, the source gap, and an explicit `DRAFT_NOT_RELEASED` stability value.
Each descriptor is a deterministic `google.protobuf.FileDescriptorSet` built
without source info. A comment-only source change may produce a new source hash
while retaining identical descriptor bytes; repeated descriptor hashes are
therefore valid, but paths and source hashes remain unique.

Existing lines and referenced descriptor bytes must never be edited, reordered,
or removed. An accepted future draft may append the next sequence number and a
new descriptor file. The executable manifest check compares this history with
the target branch and fails closed on mutation.

`just proto-breaking` resolves the configured base ref to an immutable commit
and compares the candidate with that commit's latest accepted descriptor using
Buf's `FILE` rules. A candidate cannot legalize its own breaking change by
appending a new descriptor. Only this first sequence may use its current draft
as an explicit source-gap self-baseline because the base has no EMP manifest.
This is deliberately not described as compatibility with a released protocol.
`M12-001` owns release/version-negotiation policy and the first released
descriptor.

## Field-number allocation policy

1. Once a message field name or number appears in a committed draft descriptor,
   it remains allocated forever within that package major version.
2. Removing a field requires reserving both its old number and its old name.
   Reservation is necessary even when Buf's stricter `FILE` policy also rejects
   the removal as source-incompatible.
3. Add new fields at the lowest sensible never-used number; do not renumber or
   compact existing fields. Never use Protobuf's reserved 19000–19999 range.
4. Every enum keeps an `UNSPECIFIED = 0` value. Existing enum numbers are never
   reassigned, and removed values reserve both name and number.
5. Breaking public semantics require the RFC/human-approval path and a new
   versioned package; a regenerated descriptor is not permission to break EMP.

The descriptor history, current-source descriptor byte binding, reserved-field
checker, Buf breaking gate, and negative fixtures jointly enforce this policy.
The JSONL ledger is evidence, not a tool for rewriting historical allocations.

## Hash construction

The schema hash recursively processes canonical `proto/engram/**/*.proto`
files in sorted relative-path order. The additive, unreleased demo namespace is
included in the same receipt; it does not release or broaden EMP v1. For every file
it hashes UTF-8 path bytes, a NUL byte, the exact file bytes, and a trailing NUL
byte. The descriptor hash is SHA-256 over the exact `.binpb` bytes. Recursive
discovery ensures a later nested source cannot escape the receipt.
