# NP-GOV-01: Unitree and G1 source-review increment

Status: **IN_PROGRESS; source review, implementation and qualification remain incomplete**.
Delivery baseline: `524665c29643fe701fc4f72a221cc8a79ba2a584`.

This additive evidence delivery retains 11 individually read Unitree/G1 runtime
files, totaling 2,455 lines, at upstream commit
`3d65f28cc7a3dbb8a68780fedda09e7dfe2b15e6`. They are disjoint from the
[previous 128-file review](NP-GOV-01-review-expansion-20260910.md), whose archive,
manifest and report remain byte-identical.

The combined source-plan census is **139 of 2,513 files**, with **2,374 missing
and zero invalid supplied rows** after a documented serialization correction.
This is file-review coverage, not a product implementation percentage, task
completion, hardware support or qualification result.

## Retained evidence and correction

The [increment archive](../campaigns/native-runtime/evidence/native-source-reviews-139-increment-20260910.tar.gz)
contains the 11-file review JSON and narrative, exact file/blob and content
SHA-256 metadata, combined 139-file plans, both checker reports, original
schema-rejected inputs, the exact checker source and prior-reference closure.
The [member manifest](../campaigns/native-runtime/evidence/native-source-reviews-139-increment-20260910.manifest.json)
records all 18 member hashes and byte counts. Archive SHA-256:
`61cd92c60a381700e376e4f7336b55744a7b654692a80c9fd646b9d5b2a52b05`.

The first checker correctly rejected the 11 new rows because their additional
`content_sha256` field was outside its closed schema. The original inputs and
failure report are retained. Moving these hashes to a separate sidecar produced
139 accepted plans on the second run; no source findings changed. Both checker
runs exited 1: the first had malformed new rows and missing dispositions; the
corrected run has only the 2,374 missing dispositions. Neither result certifies
implementation or qualification.

The archive includes the exact prior combined-plan member and manifest, linked
by hash to the unchanged previous archive. Packaging verified safe regular-file
member names, exact member bytes, disjoint 128-plus-11 union, content hashes
against pinned Git blobs, and preserved previous evidence. No upstream source
payloads were copied into the repository beyond the already retained archives.
The original generator and rejected JSON are historical development evidence;
`reviewed.json` and `combined-reviewed-139.json` are the corrected inputs.

## Implementation implications

The reviewed files cover WebRTC connection lifecycle, G1 high-level DDS and
WebRTC adapters and protocols, command dispatch helpers, embodiment metadata,
whole-body DDS control, and MuJoCo connection wrappers. Concrete followups are:

- Preserve rejected, sent, acknowledged and measured outcomes. A helper currently
  ignores response dictionaries and can call an unsupported arm command successful.
- Bound connection, shutdown and mode-release work. Await owned disconnect and
  stop operations; old duration commands must not outlive their generation.
- Enforce command freshness and limits at the SDK boundary. Cached whole-body
  samples republished with current timestamps must not count as fresh measurements.
- Bind calibration and hardware variants to exact artifacts, and keep simulator
  no-ops, physics observations and hardware effects distinct.

Per-file proposed capability/task/target/test-selector links are in the archive.
Every proposed acceptance scenario remains **PROPOSED_NOT_IMPLEMENTED / NOT_RUN**.
No upstream package was imported or executed, and no SDK, hardware or simulator
was run. Apache-2.0 source headers do not clear every dependency, model, mesh,
firmware or calibration artifact. The optional native profile remains disabled;
this delivery accepts no locked decision, policy change or physical authority.

## Validation boundary

Archive/member/hash/union verification passed. Narrow repository-aware links,
strict documentation build and whitespace checks are recorded in the external
`engram-source-reviews-139-delivery` receipt directory. Full `just fmt`,
`just lint` and `just test` are deliberately not rerun for this assigned
additive documentation/evidence delivery. No executable implementation,
contracts, dependencies or generated bindings change, and no implementation
acceptance or upstream qualification is advanced.

Observed narrow checks: repository-aware links passed; strict MkDocs build
passed in 1.83 seconds; `git diff --check` passed. Exact commands, exit codes,
logs and hashes are retained in the external receipt directory above. Only
this result paragraph was added after those checks.
