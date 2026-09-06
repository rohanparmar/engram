# E-03 prerequisite — pinned native package-index consumer

Status: **bounded decoder implemented; native verification and E-03 acceptance
remain incomplete**. Base `2b4a19c105251e8fcd6e88e5f80e3c180c5c0f59`, task branch
`task/E-03-native-index`. This is an approved Engram-only prerequisite to the
original C-02 native contracts and E-03 verified import; canonical task statuses,
protocol descriptors, source registries and the released consumer tuple are
unchanged. Independent fixed-point review and integrated full gates follow.

## Source and implementation boundary

The original E-03 task requires tracking verified sessions/evidence and states
“No belief is produced from a missing or hash-mismatched evidence object.”
Parsing an index cannot meet that acceptance condition. This slice supplies
only an actual index consumer needed by a subsequent authenticated native
document owner. It creates no Event, source admission, receipt, Claim, Belief,
database row, filesystem read or reusable authorization token.

`engram_core::homewalk_native_index::decode_package_index(wire,
maximum_manifest_bytes)` checks a nonzero caller-owned resource budget before
parsing, canonical closed JSON, exact `u64` sizes, native constants, kinds,
content-addressed paths, scoped IDs, compression, applicability/privacy metadata,
ordering, uniqueness of paths, format limits and checked totals. It independently
recomputes native `index_sha256` and framed logical `content_sha256`, retaining
the separate full raw-document SHA-256 and original bytes. Returned fields are
private with immutable getters; errors carry no raw document values and index
debug output is redacted. The native format permits duplicate artifact IDs at
different paths, so artifact lookup explicitly returns ambiguity, never a first
match. Privacy metadata is not current consent or evidence-access authorization.

The exact pinned primary sources, three literal native digests, fixture-specific
CC0 notice, source nuance and public seam are recorded in the
[native index contract](https://github.com/generalrobotics/engram/blob/main/specs/homewalk-demo/v1/native-index.md). The golden
fixture preserves the original **absence of a trailing newline** using base64.
No Homewalk implementation code was vendored. The canonical consumer manifest
was refreshed through `generate_manifest.py --write`, including the new decoder,
contract/provenance document, golden bytes, independent vectors and generator.

## Test-first evidence

Public Rust tests call the real decoder. Initial missing module/getter failures
are recorded as compile-time seam REDs, not behavioral evidence. The meaningful
behavioral REDs independently showed a changed self-hash accepted as `Ok` and a
self-sealed wrong archive constant accepted as `Ok`; production corrections then
passed the same tests. The logical-content negative preserves a valid index
self-hash, so a self-hash failure cannot mask a missing logical check. Structural
negative cases are independently self-sealed before passing to the public seam.

Seven Rust tests cover three distinct native hash recipes, semantic negative
cases, duplicate/unknown/missing JSON fields, noncanonical and overflowing
integers, explicit budget failure, independently sealed vectors, ambiguous
artifact IDs, checked resource totals, and inclusive entry-count bounds. The
65,536-entry and 512-GiB total controls deliberately reach `HashMismatch`, while
the next value reaches `ResourceLimit`; these isolate resource checks but are
**not fully hash-valid positive fixtures**. The independent eleven-case Python
corpus includes actual valid native endpoint/metadata variants, including
128 parents, 256 UTF-8 bytes, compression ratio 100 and a declared 64-GiB entry.
Declared sizes are metadata only: no archive bytes of those sizes were opened.

The Python generator uses standard-library JSON/integer/hash/framing primitives
and no Engram decoder or generated codec. It first independently reconstructs
the pinned golden bytes, then emits disclosed synthetic variants. This is
conformance evidence, not observed execution of Homewalk's native implementation.

Observed narrow commands (managed pinned tools, `CARGO_BUILD_JOBS=2`, private
target, root-owned Python environment, `PYTHONDONTWRITEBYTECODE=1`):

| Command | Result |
| --- | --- |
| `cargo test -p engram-core --test homewalk_native_index` | PASS: seven public tests, final run 9.09 s, including a distinct 65,537th member. |
| `cargo clippy -p engram-core --test homewalk_native_index -- -D warnings` | PASS after fixing ordinary field-name and single-character-pattern lint findings; all earlier streams retained. |
| `python -m unittest discover -s tests/homewalk_demo -p 'test_*.py'` | PASS: 32 tests, final run 0.090 s. |
| `python tests/homewalk_demo/generate_native_index_vectors.py` | PASS: independent fixture drift check. |
| `python tests/homewalk_demo/generate_manifest.py --write` | PASS: mechanically refreshed 57-file manifest. |
| `just fmt` | PASS; no unrelated tracked file changes. |
| `python scripts/ci_format.py` | PASS; an initial unsupported `--check` invocation failed and is retained separately. |
| `python scripts/check_docs_links.py README.md docs specs/homewalk-demo/v1/native-index.md` | PASS. |
| `./scripts/docs.sh build` | PASS: strict documentation build, 1.22 s. |

All 29 complete development output streams, including initial compile failures,
behavioral REDs, lint failures and the corrected format-check invocation, are
retained in `/tmp/engram-native-index-evidence.HILrZ4/native-index-final-logs.tgz`,
SHA-256 `91579ebb63c86c1935f72026b40819bfff571b792237b48d395603f73bbc2a2b`.
The archive listing was verified after creation. Selected immutable stream
identities (filenames share prefix `engram-native-index-`):

| Stream | SHA-256 |
| --- | --- |
| `hashes-red.log` | `36abefdf95769b5f48842ed39433d54ae658d10b1186b0afb097184abfceec1b` |
| `semantics-red.log` | `b437e06d1f2560a50d4000c7e07e882a2017520312bf45fa1706c2e103c6782a` |
| `test-final.log` | `b6be0fc1c6891694e9fb97b197db0652f5056fa0093c041dc5588a4c61bd4a9b` |
| `clippy-final.log` | `906dcba1f0bbcb2c6335819a99c76b715b0923167afbdf2e0d1680316410c21a` |
| `distinct-boundary-final.log` | `33170aacbdd2f92299c5f26cf695b28e2b29b2ba659de3206fb602c14bd8ec0d` |
| `distinct-clippy-final.log` | `63b75cb5ba3390c5ded04c71f117eedc08690b455a317dcf3edde0e7c39d3107` |
| `python-final.log` | `63c26a0935e6963bf26ba3b08b77510cd0c84019321243d8f24319f09d55d0c3` |
| `docs-build.log` | `dab63ca74458f00a999dcff71926df630b2310a41286cd1c4bce9f3d58aaeead` |

Full `just lint`, `just test`, persistence, native archive reconstruction,
FULL_HASH_TREE, actual Homewalk/runtime/device inputs, current native consent and
source qualification are **NOT_RUN by this lane**. Parent owns the frozen
integrated gate; its concurrent E-05 gate is not evidence for this new decoder.
There are no database/protocol/generated changes requiring a new migration or
descriptor in this slice. Native format limits remain distinct from the later
owner's server byte budget and 64-MiB archive execution ceiling.

## Remaining work and rollback

The document owner still must authenticate the requesting controller, reopen and
bind exact admitted source selections under current policy, resolve the index
to actual archive members, reconstruct the other native hash-tree aspects and
qualify the native session/clock/frame/quality before constructing any private
observed-origin proof. This decoder alone cannot satisfy E-03 native verification,
E-04 identity allocation, E-05 qualification, Claims/projection or joint acceptance.
Rollback is an additive consumer revert plus mechanical manifest refresh; there
are no durable data or protocol migrations to reverse.
