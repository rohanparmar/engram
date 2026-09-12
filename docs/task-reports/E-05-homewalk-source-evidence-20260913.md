# E-05 source-only selected evidence

Status: focused owner, HTTP, installed-client/cold-process, authorization and
legacy regression checks PASS. Full formatting and lint pass; full test and
independent review closure remain pending. Base: `1ada6ee55b032aa5a6a03fdc4da58eb71a9d54f0`
(public consent operator PR227). The user assigned this bounded integration slice
independently of campaign scheduling. Joint LOOP-A/LOOP-B remain NOT_RUN.

## Public behavior and boundaries

The configured Hub now exposes separate source-only metadata and selected-MCAP
GETs under `engram.homewalk-source-evidence/v1`. The Python distribution adds
`engram-evidence` and `get_source_evidence_metadata` / `read_source_evidence`.
The shared executable handoff remains `specs/homewalk-demo/v1/native-import-client.md`
under "Source-only selected evidence", with exact OpenAPI and closed JSON Schema.

Current same-actor/role MemoryRead and EvidenceRead grants and source policy
precede input inspection. A retained SOURCE_VERIFIED receipt must bind the exact
source selection. Every GET reopens all original material and verifies current
source visibility, installation, catalog, consent and final transaction state.
Reads require existing reference bindings and cannot repair catalog/journal state.
Original v1/v2 import and v2 metadata surfaces keep their versioned contracts.

The derived MCAP contains only selected original messages and required original
schemas/channels, with unchanged payloads, sequence and clocks. Whole-original and
derived-output hashes are distinct. No unselected message, attachment, locator,
clock calibration, semantic observation or positive qualification is returned.
Limits are explicit: 1 MiB metadata, 64 MiB source/output, 256 selected messages,
bounded index dimensions, three blocking workers, two-second intake and 30-second
owner deadline. Worker permits survive cancellation of blocking work.

The fresh client validates closed metadata, exact scope/reference, singleton
transport correlations, sizes and hashes. `read_source_evidence` makes fresh
metadata and raw reads within one 35-second deadline; it accepts no cached permit
and has no retry or original-file fallback. The CLI reads at most 1024 private
stdin bytes in five seconds and atomically creates a new mode-0600 MCAP file.
It does not replace existing paths. Typed denied/unavailable/changed reads return
no fallback evidence. A published file survives a later stdout failure.

## Observed development evidence

| Seam / check | Result and retained log |
| --- | --- |
| Source-only owner, exact selector, store reopen | PASS; original payloads/schema/channel/sequence/clocks and independent whole/output digests; `/tmp/engram-source-evidence-owner-green.log` |
| Public HTTP metadata and raw MCAP | RED missing route, then PASS in 1.77 s; added exact Scope assertion RED, then PASS in 1.91 s; `/tmp/engram-source-evidence-http-green.log`, `/tmp/engram-source-evidence-http-scope-green.log` |
| Both grants/current policy before hostile input | PASS, 1.05 s; absent/wrong/reused/cross-actor/revoked grants and stale policy refuse before protected I/O/body polling; `/tmp/engram-source-evidence-source_only_evidence_http_checks_both_current_grants_and_policy_before_input-green.log` |
| Unsupported/unbounded input and nonmembers | PASS, 3.38 s, including actual two-second pending-body deadline; `/tmp/engram-source-evidence-source_only_evidence_http_rejects_unsupported_or_unbounded_input_and_nonmembers-green.log` |
| Every original, corruption/restoration and missing binding | PASS, 5.64 s; eleven missing originals refuse, restoration returns identical output, deleted binding remains absent and receipts do not change; `/tmp/engram-source-evidence-source_only_evidence_reopens_every_original_and_never_repairs_missing_binding-green.log` |
| Catalog revocation / signed consent withdrawal during I/O | PASS, 1.90 s / 2.24 s; final output denied, original signed withdrawal commits while I/O is paused; corresponding `source_only_evidence_refuses_*_during_original_io-green.log` files in `/tmp` |
| EvidenceRead revocation serialization | PASS, 1.41 s; actual advisory-lock wait, already-authorized read completes, subsequent read refuses; `/tmp/engram-source-evidence-revocation-green.log` |
| New Python SDK/CLI and existing client regression | RED missing modules before implementation; 27 tests PASS, 47.605 s; `/tmp/engram-source-evidence-client-cli-regression-green.log` |
| Metadata/OpenAPI contract | RED missing files; 2 tests PASS, 0.012 s, including exact uint64/projection/ordinal/nanosecond bounds and conjunctive authentication; `/tmp/engram-source-evidence-contract-green.log` |
| Installed CLI against cold configured Hub | PASS, 45.90 s; source submit, new receiver PID, exact selected bytes, missing-original 503, restored bytes equal, revoked EvidenceRead 403/no file, unchanged canonical inventory; `/tmp/engram-source-evidence-process-diagnostic.log` |
| Existing v2 native-evidence reads | All eight cases PASS through site-ledger harness; `/tmp/engram-source-evidence-legacy-regression-green.log` |
| Selected-message boundary | PASS, 0.01 s: 256 actual messages fit metadata and derived MCAP; 257 is ResourceLimit; `/tmp/engram-source-evidence-boundary-green.log` |
| Offline package qualification | PASS, 3 tests in 2.012 s: canonical staging, wheel/sdist build and isolated rebuild/install, both installed entry-point help checks and synthetic status GET; `/tmp/engram-source-evidence-package-green.log` |
| Full formatting / lint / affected Clippy | PASS; `/tmp/engram-source-evidence-final-fmt.log` (formatter completion), `/tmp/engram-source-evidence-lint.log` (terminal Static checks completed), `/tmp/engram-source-evidence-clippy-3.log` (all Hub targets, 8.50 s). C-02 inventory regenerated: 490 files |

The initial installed-client attempt failed before receiver startup because the
offline protobuf dependency was unavailable to the isolated installer. Installing
through the existing SHA-verified wheelhouse passed; the same configured test
then returned EVIDENCE_PENDING rather than SOURCE_VERIFIED. An unchanged
functional retry with a more informative assertion passed the complete journey.
The transient pending cause was not established; it is not called a fixed defect
or hidden by an automatic retry. Logs: `/tmp/engram-source-evidence-process-green.log`,
`/tmp/engram-source-evidence-package-prerequisite-green.log`,
`/tmp/engram-source-evidence-process-green-2.log` and the successful log above.
The complete root gate must exercise this case again at the fixed reviewed pin.

Initial all-target Clippy exposed the private verifier test double's new required
read-only method, test-future stack sizes and ordered long-function annotations.
The test double keeps its no-I/O assertion, large fixtures are boxed, the error
mapping borrows its input, and annotations state why ordered checks remain together.
No authorization or resource threshold changed. The first manifest verification
after formatting correctly reported drift; the canonical generator's `--write`
mode regenerated it. Earlier logs are retained alongside the passing checks.

Focused PostgreSQL cases serialize within this worktree. Earlier cases ran beside
the separate consent-operator full gate. Only owned disposable containers/files
are removed. Test originals are existing synthetic MCAP/aa9 materials, with actual
native checks and installed processes; they are not producer/device acceptance.

```sh
bash tests/homewalk_demo/native_import_postgres.sh native_startup::source_import::evidence::source_only_installed_evidence_reads_after_cold_restart_and_refuses_missing_or_revoked
bash tests/homewalk_demo/native_import_postgres.sh native_mcap_members::source_evidence::lifecycle::source_only_evidence_serializes_evidence_revocation_during_original_io
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just fmt
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just lint
./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just test
```

Configured installed-client tests require
`ENGRAM_NATIVE_IMPORT_WHEELHOUSE=/tmp/engram-memory-wheelhouse-20260912`;
full testing uses the same verified path through `UV_FIND_LINKS`. Pinned toolchain
caches are shared explicitly; the worktree-local mise binary was independently
SHA-verified before CI fixtures. Frozen pnpm installation ignores scripts and
preserves the lockfile/build policy.

## Compatibility, provenance and remaining acceptance

Independent Standards and Spec reviews at `6d5597d89e1e16b4fba31d185aed7ac4fe8bf988`
each found two issues; reports are `/tmp/engram-source-evidence-standards-6d5597d.md`
and `/tmp/engram-source-evidence-spec-6d5597d.md`. The Standards axis identified
missing CLI output-failure tests and inaccurate failure-status documentation;
the Spec axis identified SDK point-selector acceptance and the same status error.
No heuristic smells were reported. These corrections await independent closure:

- Public SDK point-selector vectors first failed four negative subcases, then
  passed with exact time/frame point semantics, orphan-end refusal and frame
  overflow refusal; original null bounds remain unchanged. The complete focused
  client suite passes seven tests in 15.404 s. Logs:
  `/tmp/engram-source-evidence-point-selector-red.log` and
  `/tmp/engram-source-evidence-review-client-green.log`.
- Actual CLI subprocesses exercise zero file-write capacity before publication
  and a closed stdout pipe after publication. Both return secret-free typed
  OUTPUT_UNAVAILABLE; unpublished temporary bytes are removed, and a published
  exact mode-0600 file survives stdout failure. The seven-test suite includes
  these cases; the earlier six-test pass took 12.377 s in
  `/tmp/engram-source-evidence-output-failures-green.log`.
- The shared handoff now agrees with the canonical failures: unsupported
  contracts are 400, changed originals are 403/UNAUTHORIZED/UNTRUSTED_SOURCE,
  409 is a canonical owner conflict, and 415 is unsupported encoding. The actual
  installed CLI/cold configured-receiver case passes in 6.89 s, including exact
  changed-original 403/code/reason and no output file or canonical effects:
  `/tmp/engram-source-evidence-process-review-green.log`. This run also reaches
  SOURCE_VERIFIED directly; the earlier transient pending cause remains unknown.

Full formatting and lint after these corrections pass in
`/tmp/engram-source-evidence-review-fmt.log` and
`/tmp/engram-source-evidence-review-lint.log`; the latter includes all-target
Clippy and terminal Static checks completed. The canonical C-02 inventory remains
490 files. Full testing and independent closure are still required.

No dependency, canonical protobuf or migration changes. Exact retained source
decoders, canonical MCAP indexing/projection, capability revocation latch, consent
journal and transaction owners are reused. The C-02 inventory is regenerated from
canonical files; no generated binding is hand-edited and no third-party fixture
is copied. A dirty development package is not the clean consumer SDK handoff.

This provides source-only exact evidence consumption. Actual producer profile
admission, public runtime-login provisioning, arbitrary image OBJECT/PLACE
identity, candidate-free HUMAN teaching, qualified observations/history and the
Homewalk-owned joint loops remain required. No metadata response is advertised
as populated memory or evidence of physical accuracy.
