# NP-GOV-01: storage and native recording review increment

Status: **IN_PROGRESS; source planning only**. Delivery baseline:
`790a940c1f2f0e0e5df31d00349ffe186092f2dc`.

This additive package retains the background source review by
`/root/uuid_standards`: 30 individually read pinned DimOS files, totaling 4,106
lines. Packaging by `/root/native_census` verifies source identities and exact
union; it does not independently claim to have reread those 30 bodies.
Upstream commit is `3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6`.
The [prior 153-file delivery](NP-GOV-01-recording-review-20260910.md), its payloads
and the older 139-file evidence remain unchanged.

The combined registry contains **183 of 2,513 source-file plans**, with
**2,330 missing**. This is source-review coverage, not implementation percentage,
parity, full NP-GOV-01 completion or runtime qualification.

## Durable evidence

The [increment archive](../campaigns/native-runtime/evidence/native-source-reviews-183-increment-20260910.tar.gz)
and [member manifest](../campaigns/native-runtime/evidence/native-source-reviews-183-increment-20260910.manifest.json)
retain 14 regular-file members: the research findings and closed-schema plans,
source hash/license metadata, mapped task excerpts, combined183 registry,
exact prior153 member and archive reference closure, and focused checker source,
command receipt and full report. No upstream source payload is newly copied
into the repository. Archive SHA256:
`615e606075dca168d4807cfa8c647c139e1636ef469d5fca8fd32d4ce3076885`.

## Concrete adaptation constraints

The reviewed surface covers stores/backends, SQLite registry/blob/observation/
vector persistence, codecs and their source tests, Rust recorder executable
sources and its Cargo/Nix configuration. The author identifies:

- Artifact-selected Python imports and pickle decoding must not become an
  untrusted evidence-reader interface. Use installed bounded schemas/codecs.
- SQLite metadata, external blobs and vectors need explicit commit/recovery
  ownership. Index rebuilding must not delete admitted originals.
- Bound bytes, decompression and TF expansion as well as queued job counts;
  preserve capture/receipt/deadline clocks and durable gap manifests.
- JPEG, including 16-bit high-byte quantization in the inspected codec, is an
  explicit derivative. Original bytes must remain separately attributable.
- Source test cases and build-system declarations are plans to port and run,
  not observed cold-reader, kill-recovery or throughput evidence.

Every file retains exact capability/task/target/proposed-selector mappings and
its own limitations. All proposed tests remain NOT_RUN and all implementations
remain unclaimed. License/header findings do not clear dependencies or
redistribution. This work activates no native architecture, model, runtime,
policy, consent exception or hardware.

## Focused validation

The existing `scripts/native_source_review.py` invocation exited **1**, as
expected for SOURCE_REVIEW_PLAN_BLOCKED. It accepted all **183 supplied rows**;
2,330 tracked files remain without dispositions. Its exact command/output are
archived. Packaging independently verified all 30 new content SHA256/Git blob
identities against the pinned checkout, disjoint153-plus30 exact union, safe
regular-file member names and every archived member byte/hash.

Repository-aware Markdown links and `git diff --check` passed. External receipts
are in `/tmp/engram-native-storage-census-20260910/delivery`. Full `just fmt`,
`just lint`, `just test`, strict site build, upstream tests/builds/imports,
downloads, services and hardware are **NOT_RUN** under this bounded additive
source-evidence assignment. No executable product code or contracts change.
Independent root review remains pending; this author does not push, open a PR
or merge this delivery.
