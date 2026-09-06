# E-03 complete native archive byte-consistency prerequisite

Base: `cd413c6c2d6794e9dc7a5b6d0e16612fd76d83fa`; branch
`task/E-03-native-archive`. This is the explicitly assigned pure C02/E03 native
container/index/member-byte owner, not completion of campaign E03, native
verification, source authentication, identity mapping or physical qualification.
Original source tasks and canonical statuses remain unchanged.

## Delivered interface

The public `decode_native_archive(exact_wire, NativeArchiveLimits)` returns one
opaque immutable result only after every local/central record, mandatory ZIP64
trailer, compression stream, CRC, canonical index and indexed member passes.
The original archive is borrowed; STORE stays borrowed and fixed-literal
DEFLATE owns bounded decoded buffers. Callers can borrow the unchanged
`PackageIndex`, original encoded and decoded member bytes and raw archive hash.
Path lookup is exact. Artifact-ID lookup preserves the existing index owner's
explicit ambiguity. No public constructor, Deserialize or mutation bypass,
secret input, asserted source permission or partial member set is exposed.

`specs/homewalk-demo/v1/native-archive.md` specifies all ceilings and exclusions.
No Hub/source-admission, protocol/schema, database, source-policy, qualifier or
existing fixture bytes are changed. Root composes retained exact source access;
the sibling hash-tree owner remains separate.

## Source and dependency provenance

Read actual pinned Homewalk revision
`fceb11b0879f276d4a7094dfaada74a9c7df1810`: native Rust sealing and verification,
Python ingestion and package sealing/verification contracts. Authenticated
GitHub reads are inspection, not execution or redistribution of implementation.
Research receipt: `/tmp/engram-native-archive-evidence.ufB5tw/research.md`.

The native format requires—not forbids—a canonical ZIP64 end record and locator.
Its DEFLATE_FIXED_V1 is a single final fixed-Huffman **literal-only** block.
General dynamic/stored-block/LZ streams are intentionally rejected even if a
general decoder recovers the same bytes. STORE is also implemented. Fixed
native header metadata and no-entry-extra rules apply under the64MiB ceiling.
Existing PackageIndex owns native canonical hashes, paths and metadata/scope.

Parent approved already-locked `crc32fast=1.5.0`, MIT OR Apache-2.0, as a direct
core dependency. Actual Cargo resolution updates exactly one dependency edge in
each root and Hub fuzz lockfile; no package, version, checksum or compression
library changes. The source is https://github.com/srijs/rust-crc32fast and the
installed package metadata records its license. No native implementation,
spatial example, third-party weights, private evidence or secret is copied.

Python standard-library struct/zlib/zipfile/hashlib independently constructs and
checks synthetic ZIP64, compression, CRC and hashes. The existing independent
index oracle is reused; the original pinned CC0 index remains byte-identical.
Synthetic session/clock JSON and byte-array artifacts are not native capture.
The old native golden package MCAP member is a JSON stub; this lane does not
misrepresent it as real MCAP or copy a new upstream archive.

## Test-first and resource evidence

The agreed public decoder seam was tested first: a genuine failed public decode
was retained before implementation, then the same independent positive passed.
The suite checks exact encoded/decoded bytes, separate archive/index identities,
opaque Debug, absent/ambiguous lookups, complete indexed membership, CRC and
content mismatch, scope/privacy/index drift, every local/central header byte and
ZIP64 trailer byte, mandatory/duplicate/missing tails, truncation, EOF, unsafe
paths and native/noncanonical compression controls.

Runtime-generated synthetic archives exercise the actual67,108,864-byte archive
ceiling and actual65,536-member count including index. Large blobs are not
committed. One extra byte is rejected before parsing. Complete independently
ZIP/CRC-checked65,537-member input is a negative, not a truncated fixture.
Lower caller aggregate budgets prove exact acceptance and one-byte rejection
after a valid prefix. Deliberately allowing one excess decoded byte made that
test fail on an unexpected opaque Ok; restoring the production guard closes it.

The64MiB decoded aggregate exact-positive endpoint is unreachable under both
archive and literal-only codec constraints: encoded payload never shrinks, and
container overhead is positive. This is documented as a mathematical ceiling,
not supplied as fake acceptance. Zero/over-ceiling trusted limit configurations
are independently rejected. No partial decoded collection can escape Err.

## Commands and delivery status

All exact development streams live under
`/tmp/engram-native-archive-evidence.ufB5tw/`. Managed tool caches, Python venv,
jobs2 and a private Cargo target were used; no root worktree was edited.

```sh
python tests/homewalk_demo/generate_native_archive.py --write
cargo test --offline -p engram-core --test homewalk_native_archive -- --nocapture
cargo test --locked -p engram-core --test homewalk_native_archive -- --nocapture --test-threads=1
cargo test --locked -p engram-core --test homewalk_native_archive native_archive_budgets_include_index_and_previously_verified_member_prefix -- --nocapture
cargo metadata --manifest-path services/hub/fuzz/Cargo.toml --offline --format-version 1
cargo clippy --locked -p engram-core --all-targets -- -D warnings
cargo test --locked -p engram-core -- --test-threads=1
just fmt
just lint
./scripts/check-migration-history.sh cd413c6c2d6794e9dc7a5b6d0e16612fd76d83fa
ruff check tests/homewalk_demo/generate_native_archive.py tests/homewalk_demo/test_native_archive.py
PYTHONPATH=python:gen/python python -m unittest discover -s tests/homewalk_demo -v
python tests/homewalk_demo/generate_manifest.py --write
```

Observed: whole core **204 tests plus two compile-fail doc tests PASS**, including
seven archive tests in32.91s; ordinary Python **34 PASS**; focused all-target
Clippy3.68s PASS; `just fmt` PASS; refreshed73-file manifest and exact synthetic
fixture regeneration PASS. The aggregate mutation RED failed on an unexpected
opaque Ok, and the restored guard passed in the final core run.

`just lint` **FAIL** at migration ancestry: its nested `scripts/db.sh
verify-source` invokes `check-migration-history.sh` without an explicit base and
therefore resolves moving `origin/main` to
`6bffec78cd6a8323bb2131a4e43cf61929e9b77a`, not an ancestor of this fixed lane.
The outer `ENGRAM_MIGRATION_BASE_REF` variable does not override that invocation.
No shared script, ancestry proof or branch was weakened. Earlier lint steps
include successful docs/proto/source checks and inherited unconsumed private
native-reader warnings. Remaining lint steps after migration verification were
NOT_RUN; root's integrated branch genuinely includes main and owns that rerun.
The explicit immutable migration check uses the assigned base instead.

Retained unsuccessful development streams: initial Clippy's three formatting/
documentation idioms (fixed without suppressions); initial Python/manifest
checks before mechanical manifest refresh; an initially misclassified privacy
negative that merely raised package privacy to the existing member level.
The corrected negative explicitly puts a PUBLIC member below RESTRICTED
package scope, then rehashes the validly formed index. No production privacy
rule was changed to satisfy that test.

Selected exact stream SHA256 values in the evidence directory:

| Stream | SHA256 |
|---|---|
| public-red.log | `028457a7a33892a4e8b24edf98962bc85aa674d845e3a1ce8721f0a2b0cd7175` |
| public-green.log | `3023054301a10f8296f7d262c9cd7757a098d2b8aaebcc6d440a69b97b4ba8ef` |
| aggregate-mutant-red.log | `33651fde4af2f062ae34073679f14fd3c3be546f023c601f512e8a5b6ae8199f` |
| core-restored-green.log | `0b4876f155dfa5d87b6646909cbed8df319e5c186567c2486b3fa249a2596498` |
| python-final.log | `0283f453e4801a6e9ff905e264cee9de6c9ae730c79c425144802d9f9af5b620` |
| clippy-final.log | `0966cd9d2be519e81a0f266edfb855c55ab4f1bacc04ef4b890ea809848decf3` |
| fmt-final.log | `0f0c2ae28b458fec20eb545f46a437925418b448f58ca3be07ff6a710cb1826b` |

Fixed-head independent review and combined full `just test` and persistence
remain parent-owned, NOT_RUN for this checkpoint. No earlier root gate is
borrowed and no native/cross-repository/device/full campaign acceptance is
inferred. Final delivery rechecks observed explicit immutable migration PASS,
`just fmt` PASS, focused all-target Clippy PASS2.07s, Ruff PASS, Python34 PASS
and73-file manifest PASS (`*-delivery.log`, `migration-explicit.log`). These
do not relabel the failed full lint run. The lane stops at its signed checkpoint
for independent review.
