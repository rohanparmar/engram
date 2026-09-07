# C-02 native manifest and receipt prerequisite

Base `d534b49686c802e2fe0cbc94f8bc17d28cb9eb06`; branch
`task/C-02-native-manifest`. This is the assigned pure C-02/E-03 consumer slice,
not acceptance of the original campaign tasks or mapped M1-004/M1-006/M2-002/
M2-003/M4-007 work. Their task statuses, dependency graph and source bytes are
unchanged. The existing maintainer campaign approval covers additive creation;
full native composition and current source/consent authority remain owner work.

## Implemented

`crates/engram-core/src/homewalk_native_manifest.rs` and its private validation
module implement the pinned native SESSION_MANIFEST intrinsic schema, ID/scope,
ordering, references, capability intersection, privacy-label selfhash and native
microsecond time semantics. The actual MANIFEST_VALIDATION_RECEIPT output is
closed and correlated to the decoded manifest, all seven counts, exact installed
input-file pins, original root/path, operation identity and selfhash. Returned
manifest/artifact/receipt types are opaque and redacted, with no public or serde
constructor. A public decoder result is consistency, not native execution proof.

The full supported-profile contract, exact interfaces and primary source links
are in `specs/homewalk-demo/v1/native-manifest.md`; the new receipt JSON schema
describes existing native output fields rather than inventing a producer. The
five input pins were independently SHA-256 checked against read-only authenticated
Homewalk blobs at `fceb11b0879f276d4a7094dfaada74a9c7df1810`.

Native extensions and statuses are preserved. Unbounded Python integer tokens
outside i64/u64 and lone escaped surrogate strings are explicitly unsupported
receiver representations; they fail closed without rounding or normalization.
The explicit byte/depth budget bounds parsing. Native PUBLIC/participants
intersection and schema-only versus actually parsed timestamps are preserved,
not replaced with new privacy or time policy. UNKNOWN/DENIED consent metadata
does not become permission. The native manifest/privacy date owners permit local
year endpoint offset-spill; the separate consent UTC-normalization rule is not
silently imposed on them.

## Compatibility, safety and provenance

- No protobuf, descriptor, generated binding, registry, HTTP route, database
  migration, source-policy lifecycle, Claim, projection or physical effect changes.
- The existing AR canonical encoder is mechanically extracted into private
  `homewalk_native_json`, retaining its observation-local error adapter and all
  original fixtures. Signed integer/floating zero and exact raw bytes are not
  changed. New consumers own their own duplicate/schema/numeric checks.
- By explicit parent approval, core adds the already locked chrono 0.4.45 edge,
  with only `std` and no default features. Cargo-generated root and fuzz lock
  changes each add only that dependency edge; no package/version moves. Shared
  timestamp comparisons use signed integer microseconds, not floating-point Unix
  time. Workspace feature-unified compatibility requires a new integrated gate.
- All committed manifest fixtures are Engram-authored synthetic data with an
  independent Python standard-library JSON/hash/datetime oracle. No upstream
  implementation or example is redistributed. The original source example was
  fetched into `/tmp/engram-native-manifest-source.NXIR1H/` only for an explicit
  read-only Rust consumer check; its synthetic Python oracle receipt is not a
  native runtime receipt. Neither source file enters the evidence archive.
- Original producer root/path strings never authorize receiver I/O. A path
  collision with a pinned native input is accepted only with that exact pinned
  byte digest; it cannot erase source provenance. The separate Hub owner still
  needs trusted source/verifier/export configuration, exact evidence/archives/
  index/full-tree/member checks, current consent and commit-time rechecks.

## Tests and development evidence

The public seams are the two decoders and opaque getters. Independent fixture
coverage currently includes 21 positive manifests, 73 hash-valid intrinsically
invalid manifests, 29 hash-valid uncorrelated receipts, an independently signed
manifest with a deliberately wrong privacy selfhash, and 34 actual collection
endpoint recipes. The recipes construct full arrays and compare exact raw
digests/lengths to Python before decoding; they do not only mutate declared
limits. All ten bounded collection families have real inclusive/overflow cases.

Observed RED/GREEN sequence:

1. Missing manifest public module RED. A Rust slice comparison compile error and
   one overlong expected synthetic-ID literal were corrected; neither is reported
   as a production regression. The actual original ID is preserved.
2. Missing receipt seam RED, followed by both public positive controls GREEN.
3. Missing microsecond getter RED, then a genuine behavior RED: lowercase `z` in
   the schema-only embedded consent timestamp was incorrectly treated as a field
   parsed by native `parse_utc`. The narrow schema-only adaptation made the
   independent corpus GREEN without changing retained strings/hashes.
4. Fourteen independent guard mutations each produced a public-test failure:
   clock inclusive/overflow and every other collection-family overflow, privacy
   selfhash, manifest selfhash and receipt input-pin checks. Both production files
   were restored byte-identically after the experiments. Receipt input negatives
   independently recompute operation identity and selfhash, so a downstream hash
   mismatch cannot mask the input-pin guard's removal.

Observed narrow results:

- `cargo test --locked -p engram-core`: 212 PASS including four compile-fail doc
  tests; the optional source-read test is the single ordinary ignored test.
- Explicit `pinned_original_example_allows_same_byte_input_path_collision
  -- --ignored`: one PASS using exact original digest
  `5551dc29cff399f01d229043938f06cbe5425b5cde1d7529be1b083ad887b32a`.
- Focused all-target core Clippy PASS after splitting intrinsic sub-record
  validation and retaining typed immutable getter facts.
- `just fmt` PASS; managed dependencies were reused from local caches, with no
  pinned package updates.
- The first aggregate Python run had one stale-consumer-manifest failure; the new
  Python oracle tests themselves passed. A later managed-system-Python invocation
  lacked protobuf and produced seven import errors. The corrected exact root-venv
  invocation after manifest regeneration passed all 37 tests. Neither failed
  invocation is omitted from the retained streams.
- Independent oracle generation and the 76-file consumer manifest verification
  PASS; final all-target core Clippy, repository-aware changed-document link
  checks and `git diff --check` PASS. The original AR fixture remains byte-exact
  at SHA-256 `697f51a7474e0ce8b57a65c276fa068fb9a24a886199b76f43b2eb67987132af`.
- `just lint` FAIL: 21 dead-code diagnostics in the unchanged, not-yet-consumed
  `services/hub/src/evidence/native_documents.rs` owner inherited from the base.
  No diagnostic is suppressed and no complete lint acceptance is claimed. The
  preceding static checks ran; checks after the failed workspace Clippy did not.

Exact command streams are retained under
`/tmp/engram-native-manifest-evidence.aJFvwa/`. Commands use the trusted root
tool cache/mise installation, two Rust build jobs, this worktree's private target
and the immutable base for protocol/migration/DCO comparisons. No complete
`just test`, PostgreSQL or persistence gate runs in this parallel lane. Parent
owns independent two-axis review and the new clean combined gate; no old fixed
gate is borrowed for these code or dependency-edge changes.

This signed implementation prerequisite is released before portable log packaging
so the other native consumers can reuse the tested private JSON/time helpers.
The original local command streams remain retained at the path above; an archive
and independent review are pending, not asserted by this checkpoint.

## Remaining acceptance

The pure consumers cannot establish authorized native execution, complete/current
consent, measured capture qualification, package membership, model or identity
admission, Claims/projection effects or COMPLETE imports. They do not complete
original C-02 interoperability, E-03 staged-runtime acceptance, Swift/device
testing or the full campaign. Parent integration must consume these exact facts
through the actual retained source/evidence owners, with independent review and
fresh combined tests. No native Homewalk code was executed or changed.
