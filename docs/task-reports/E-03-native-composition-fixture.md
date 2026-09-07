# E-03 native consumer composition fixture

Status: tested Engram-owned synthetic prerequisite, not E-03 or cross-repository
acceptance. Base: `3958f612ee5b737c95191296391881fb952d3209`. This bounded
assignment leaves original source hashes, canonical statuses and the reviewed
foundations unchanged. It changes no production verifier, getter, schema,
dependency, Event, source policy, current consent authority or import state.

## Outcome and exact inputs

`specs/homewalk-demo/v1/fixtures/native-composition.json` now contains one coherent
ten-role byte set and a second independently rebuilt scope for substitution tests.
Each ordered `documents` entry retains role, original base64 bytes, byte count
and exact SHA-256. These are fixture containers, not new native wire wrappers or
signed source selections. `consent_corpus_utf8` is the existing auxiliary corpus
contract over original participant, explicit-consent and future-revocation records.
`consent_request` is historical request data, never a capability.

| Role | Exact retained input |
| --- | --- |
| 1 | Synthetic canonical HOMEWALK_ZIP_V1 archive |
| 2 | Full native session manifest, exactly the archived manifest member |
| 3 | Complete canonical package index, exactly the archived first member |
| 4 | Native-shaped unsigned seal receipt, explicitly NOT_CONFIGURED |
| 5 | Actual native package-verification receipt family |
| 6 | Full seven-class native tree and its build receipt |
| 7 | Existing tree verification projection, original request/bindings and receipt |
| 8 | Actual manifest-validation receipt family and immutable compiled input pins |
| 9 | Native per-request EXPORT consent receipt |
| 10 | Native per-request EXPORT privacy receipt over the full manifest label |

Existing independent Python generators own the hash/framing/ZIP/native record
recipes. The new generator composes them; it does not copy Homewalk source or
rewrite their interfaces. Raw bytes, JSON self-hashes, framed logical/seal/tree
identities and Merkle roots remain distinct. Privacy, native IDs, parent lineage,
applicability, actual sizes and artifact references are consistently bound.
The export label's consent receipt references the original grant operation;
there is no fabricated circular binding through the finished archive.

All seven leaf classes remain present. LOGICAL_RECORD and MEDIA_RANGE select
exact existing MCAP message payload byte ranges; STREAM_CHUNK selects the whole
same MCAP; ARTIFACT selects the full AR document; INDEX selects actual retained
clock metadata; MANIFEST selects the full native manifest; FINAL_PACKAGE_RECEIPT
binds the independently computed content root. Repeated source bytes are not
claimed as independent observations. The final index is not forced into a
content-root cycle, and sidecar receipts containing archive digests stay outside
that archive.

## MCAP and AR packaging: precise limits

The MCAP bytes come unchanged from Engram's existing
`adapters/mcap/fixtures/generate_synthetic_fixture.py::build_fixture`, and their
hash must match `synthetic-two-channel.expected.json`. Python's separate ZIP
reader extracts those exact bytes, and the Rust archive/index consumers verify
them. This is a genuine synthetic MCAP container, not arbitrary data relabeled
MCAP. It remains the policy-neutral camera/joint sample fixture, not actual
Homewalk sensor capture, calibrated frames, images or native AR derivation.

The session manifest lists those bytes as its EVIDENCE_LOG artifact. The index
contains both a native EVIDENCE_LOG path (which has no artifact ID) and an
ARTIFACT path carrying the manifest artifact ID; both retain identical bytes.
They are not two independent evidence roots. The manifest's declared synthetic
IMU stream has no artifact association: the policy-neutral MCAP is not falsely
declared to contain IMU samples. Stream qualification remains outside this test.

The AR_ANCHOR is an independently Engram-authored standalone indexed ARTIFACT.
Its native session/artifact/source IDs are preserved; its source_artifact_id and
source_content_sha256 bind the manifest-listed MCAP artifact's exact bytes.
Its own artifact ID is **not** listed in the session manifest. Native manifest
roles do not include AR_ANCHOR, so this fixture invents no such role and does not
mislabel anchors as EVIDENCE_LOG or DERIVED_PREVIEW. The Rust test explicitly
asserts this distinction. The anchor's transform reference is intrinsically
consistent; an actual graph, transform resolution and empirical qualification
are not supplied or claimed here.

Read-only primary-source inspection at Homewalk
`fceb11b0879f276d4a7094dfaada74a9c7df1810` established:

- [Native layout](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/crates/homewalk-package/src/layout.rs#L298)
  validates independent content-addressed ARTIFACT entries with native scoped IDs.
  `normalize_entries` binds the one SESSION_MANIFEST member's raw digest; it does
  not correlate each indexed artifact ID with the parsed manifest artifact list.
- [Native spatial contracts](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/apps/ios-capture/Sources/HomeWalkCapture/SpatialArtifactContracts.swift#L161)
  define the standalone Codable ARAnchorArtifact. The
  [Python spatial validator](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/tools/spatial_artifact_contract.py#L163)
  reads standalone example files; it does not establish MCAP record packaging.
- Inspected [ARMeshCapture journal code](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/apps/ios-capture/HomeWalkCapture/Sensors/ARMeshCapture.swift)
  and [Swift seal preparer seam](https://github.com/rohanparmar/Homewalk/blob/fceb11b0879f276d4a7094dfaada74a9c7df1810/apps/ios-capture/HomeWalkCapture/Export/Seal.swift#L246)
  do not establish a producer relation from this standalone AR_ANCHOR family to
  a session-manifest artifact or an MCAP message. This bounded inspection is not
  a claim that no other producer path exists anywhere upstream.

Thus the extra indexed AR member is useful for the public consumer fixture, not
proof of native shipping export or complete imported identity. The future Hub
`manifest_artifact_id` correlation must not silently reinterpret that field as
the extra index artifact ID. Root owns the precise production correlation and
any additional declared-member/qualification contract work.

## Tests, RED/GREEN and evidence

Public test seam: `crates/engram-core/tests/homewalk_native_composition.rs` calls
only existing public archive, index, manifest/receipt, full-tree, package receipt,
consent corpus/evaluation, access receipt and AR consumers. Test-only assertions
check cross-object relations; no new public combined authority result is minted.

The first tracer used the existing seal/tree archive composition unchanged.
Its actual archived manifest was placeholder bytes, so the real manifest
consumer returned `InvalidJson` (not a compiler/harness failure). After replacing
the fixture materials and independently rebuilding all downstream hashes, the
same public manifest test passed. Exact RED `02-public-manifest-red.log` and
GREEN `04-public-manifest-green.log`, with original generator/test snapshots,
are retained under `/tmp/engram-native-composition-fixture-evidence.lLYLcR`.

Four Rust tests pass: complete composition; fully rehashed second-scope controls
and real seal/manifest-receipt rejection; explicit consent/export correlation
mismatches; and later revocation refusing reevaluation while preserving the old
receipt bytes. The standalone access decoders intentionally accept intrinsically
valid foreign-scope receipts: their mismatch assertions prove the owner still
must compare them, not that a nonexistent production owner has done so.

Four supplemental Python tests pass, including existing closed receiving schemas,
complete seven-class tree reconstruction, actual ZIP extraction/MCAP hash and
exact historical corpus decision. Pinned Python passes three with one explicit
optional-jsonschema SKIP; the supplemental run executes that check. Core all-target
Clippy with warnings denied and Ruff pass. Exact command streams, commit/dirty
state, return codes and SHA-256 values are retained, including the real RED.
`just fmt` and strict documentation/reference/link checks pass (`13` and `15`
logs); the regenerated contract manifest verifies 122 file identities (`17`).

The coordinating root owns fresh independent review and the combined clean full
gate. Whole-core, full `just lint`, full `just test`, PostgreSQL/persistence,
Homewalk/Swift/device execution, admitted signed selections, actual native PASS,
current consent authority, transform/model/scene qualification and cross-repository
acceptance are NOT_RUN by this lane. These local tests do not advance E-03 to
COMPLETE or close C-02 acceptance.

Homewalk must consume the eventual reviewed Engram implementation revision plus
the exact updated contract/fixture manifest and unchanged full native source pin.
This task branch does not alter `HOMEWALK_HANDOFF.json` or publish a protocol release.

## Supplied consent corpus integration hook (2026-09-07)

At integration base `fe76027b7c0a7ea9ed5c4b4772a7622e667862c4`, the independent
fixture builder gains `build(site, consent_inputs=...)`. Explicit corpus/request
inputs are copied without rescoping, rebinding or mutation, so a receiver test can
first produce actual synthetic attestation/delegation bytes, then derive the
consent corpus, complete package, and finally signed coverage/enrollment. The
default retained fixture remains byte-identical. This is fixture composition,
not an authority implementation or a native execution result.

Five Python tests pass, including exact supplied corpus/request preservation,
historical receipt reconstruction, archived manifest/index identity and all ten
document hashes. The first new test failed because the fixture builder lacked
the keyword (`TypeError`); that is a missing-interface RED, not evidence of a
production authorization bypass. The implemented hook turns that same test
GREEN. `just fmt` passes with the disclosed working changes. Separately, all
eight native-material and five installation public Rust tests passed on clean
`fe76027`; their 27 unused reader/installation warnings remain explicit.

Exact commands, raw outputs, exit codes and before/after worktree identities:
`/tmp/engram-native-hub-fe76027-evidence.tar.gz`, 5,755 bytes, 11 members, five
individually verified command receipts. SHA-256:
`b0c255546387092d7ff20b3a57fbcf3f51e11321cc49e01f2857eb863cf645d9`.
The canonical manifest is regenerated and verifies 135 file identities.
Independent review of this hook, the actual joined receiver/Hub import test,
and clean combined lint/full-test/persistence remain NOT_RUN at this checkpoint.
No canonical task status, original source hash or downstream handoff changes.

## Joined receiving inputs (development, 2026-09-07)

The `generate_native_import.py` recipe now joins the receiver's real synthetic
attestation/delegation bytes, native corpus and complete package before signing
coverage and enrollment. It retains a separate opaque installation and an exact
local source profile. Consent and import use one configured `fixture` purpose
under a single site source-policy snapshot; their signing keys, source roles and
receiver/import credentials remain separate. Original standalone vectors are
unchanged. The new fixture is not Homewalk output or native qualification.

Three Python checks pass: deterministic regeneration; actual attestation/corpus/
manifest/coverage identities; and independent Ed25519 verification over exact
profile-bound command bytes, including rejection of changed bytes. `just fmt`
passes. Exact command receipts `13` through `16` are retained in
`/tmp/engram-native-hub-evidence.hKPqng`; the formatted test output is 613 bytes,
SHA-256 `3b062978284c467bbd0ddbb1a8a562bcc6d1b8c218f6863545e2062a1fc530ae`.
The regenerated consumer manifest contains 152 identities. Public Rust and actual
joined PostgreSQL import tests are now assigned their own implementation lane;
they are NOT_RUN by this fixture commit, as are its independent review and the
clean combined lint/full-test/persistence gate. No completed import is claimed.

## Joined installation scope correction (2026-09-07)

At integration base `eb1060b9e067f0defbc7dcf9961d789c7810f36a`, a new
fixture-level regression detects the standalone installation tenant incorrectly
retained by the joined recipe: `tenant:synthetic` instead of the consent request's
`tenant:synthetic-consent`. The generator now copies the exact native tenant,
site and export purpose from that joined request and regenerates its descriptor
digest. Production scope validation is unchanged. Four Python tests pass after
the observed tenant-mismatch RED; original standalone fixtures are unchanged.

Exact command streams and revision/dirty-state receipts `20` through `22` are
retained in `/tmp/engram-native-hub-evidence.hKPqng`. RED output: 1,835 bytes,
SHA-256 `19b83e1ca78f11ed0336201c2c083a6694ad4a707e295dd59cbf92f692ecf5ed`.
GREEN output: 792 bytes, SHA-256
`69e34c4a8a8f78b4ac6982b389718d3f64103b685035c37e8b86fe20f69df883`.
The separate public Rust test lane independently reproduced the same mismatch;
its corrected-fixture rerun and the actual public import implementation remain
pending at this fixture correction. Full combined lint/test/persistence and
independent joined-owner review are still NOT_RUN for this revision. No campaign
acceptance or downstream protocol release is implied.
