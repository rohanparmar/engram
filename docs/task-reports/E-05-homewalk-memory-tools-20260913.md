# E-05 — Fresh public memory commands

## Assigned slice and fixed base

The maintainer's producer-to-memory assignment requires a minimal tool-facing
wrapper after deterministic public queries, with fresh authorization, exact
evidence and denial propagation. This bounded follow-on starts at image-teaching
runtime `4b4cbbe08185723a411710371544131d6444d16b`, branch
`task/E-05-homewalk-memory-tools-20260913`. Its base PR233 remains draft and
unmerged; the base's full gate runs separately in its own unchanged checkout.

The source requirements are the explicit assignment and campaign E-05/E-17,
their E-04/C-03 dependencies, `IMPLEMENTATION_SPEC.md` sections 3.2–3.3 and
World-memory semantics, and the existing image-teaching/source-evidence HTTP,
JSON and protobuf contracts. Campaign task statuses remain PROPOSED. The assigned
bounded objective and recorded campaign approval govern sequencing; this does
not claim campaign dependencies complete.

## Implementation and agreed test seams

The public seam is the installed `engram-memory` executable operating outside
the checkout against the configured Hub. It exposes `query` and `evidence`
through the existing SDK. Query emits exact validated query JSON. Evidence
requeries and performs both existing source reads before publishing a private
new MCAP and the existing teaching item JSON. It reuses the bounded private
stdin, value-free errors and atomic no-replace publisher already shipped in
the import/evidence CLIs. Credentials remain outside model-selected arguments.

There is no new protocol, server owner, dependency, migration, generated binding,
inferred identity merge, summary cache or observation semantics. Schema 43,
receiving/v5, descriptor baseline 19 and original producer 2271d48 remain the
base combination. HUMAN PROPOSED testimony and unqualified observation remain
explicit. A local artifact is a completed authorized read, not continuing
permission; each subsequent answer/opening requires another current read.

The shared consumer specification is the existing
`specs/homewalk-demo/v1/native-import-client.md#fresh-memory-tool-command`, linked
from the shared acceptance README and installed package README. It defines the
trusted runner's private provisioning and model inputs, typed failure handling,
empty-conversation acceptance and source citations. No competing integration
specification or always-on agent service is introduced.

## Development evidence

- Query RED: missing public command module, one failure in 0.506 s,
  `/tmp/engram-memory-tools-query-red.log`. Query GREEN: exact attributed facts
  followed by fresh 403 with empty stdout, one pass in 0.660 s,
  `/tmp/engram-memory-tools-query-green.log`.
- Evidence RED: unimplemented command rejects both cases, two subcase failures
  in 1.671 s, `/tmp/engram-memory-tools-evidence-red.log`. GREEN: private exact
  bytes and attribution on success; no prefix/file after withdrawal during the
  third request, two tests pass in 1.811 s,
  `/tmp/engram-memory-tools-evidence-green.log`.
- Complete CLI seam checks: three tests pass in 2.844 s, including closed/oversize
  private input, unknown-argument redaction, existing/dangling/relative output
  refusal and no HTTP request or overwrite,
  `/tmp/engram-memory-tools-cli-tests.log`.
- Development package: three tests pass in 4.154 s, including offline build,
  byte-identical self-contained sdist rebuild, isolated installation, public help
  and fresh installed query against a synthetic loopback peer,
  `/tmp/engram-memory-tools-package-development.log`. This is dirty development
  package evidence, not a final clean artifact pin.

Commands use pinned Python/uv through `./scripts/mise.sh exec -- uv run --frozen
--group ci --group docs --group conformance`, `PYTHONPATH=python:gen/python`, and
`PYTHONDONTWRITEBYTECODE=1`. CLI checks use `python -m unittest discover -s
tests/homewalk_demo -p test_memory_cli.py -v`; package checks use
`ENGRAM_NATIVE_IMPORT_PACKAGE_INTEGRATION=1 python tests/native_import_package.py`
with the previously verified `/tmp/engram-memory-wheelhouse-20260912`.

Configured-original journeys now call the installed production command, with
empty child environment and no checkout imports. Their existing canonical
assertions and damaged-row inventories remain; the refusal journey additionally
requires public evidence denial and no new artifact after participant withdrawal.

- `bash tests/site-ledger/postgres.sh` with exact selectors under
  `native_startup::source_import::image_teaching::` passed
  `original_image_teaching_is_queried_by_name_after_cold_restart` (29.11 s),
  `original_image_teaching_preserves_same_name_identities_and_explicit_selection_history`
  (52.65 s), and
  `original_image_teaching_reads_refuse_missing_originals_and_withdrawn_consent`
  (56.07 s). All three passed, command exit 0:
  `/tmp/engram-memory-tools-configured-read-history-refusals.log`.
- The same harness separately ran
  `original_image_teaching_survives_database_process_restart`: one pass in
  31.47 s, `/tmp/engram-memory-tools-database-restart.log`. The owned PostgreSQL
  container actually stopped, connection refusal was observed, the same database
  system ID `7684971996501180443` and database OID `23460` reopened with a changed
  postmaster start time, and the installed command retrieved retained teaching
  and original evidence without reseeding. Only that owned container/volume was
  removed. A receiver restart is separately covered above.

Root `just fmt` passes in `/tmp/engram-memory-tools-fmt-1.log`; the supported
C-02 generator records 603 exact file identities. This slice preserves all
canonical migration, protobuf, descriptor and dependency bytes.

Final pre-review root fmt passes in `/tmp/engram-memory-tools-fmt-2.log`, and root
lint passes with exit 0 in `/tmp/engram-memory-tools-lint-1.log`, including
workspace/all-target Clippy (26.66 s) and static conformance. The lint invocation
skips its opt-in installed-package case (two pass, one skipped), and the bare
Python AppendEvents check reports PyYAML unavailable, omitting YAML parsing.
These omissions are distinct from the explicit three-pass development package
qualification above. Clean package qualification at committed source 77951fd1
also passes all three cases in 4.101 s in
`/tmp/engram-memory-tools-sdk-qualification-77951fd.log`. The supplemental
`uv run --frozen --group ci --group docs --group conformance python
tests/openapi_append_events_contract.py` runs with installed PyYAML and passes
the YAML check in `/tmp/engram-memory-tools-openapi-yaml-check.log` (exit 0).
The base's full gate separately stopped in the existing
`edge_client_applies_committed_pause_and_persists_ack` case with a Protocol error;
that is being reproduced in the unchanged base checkout and is not hidden by
this slice's focused receipts.

## Review corrections

Standards and Spec reviewed fixed 77951fd1 against 4b4cbbe; each reported one P2
and no runtime defect. Reports are `/tmp/engram-memory-tools-standards-77951fd.md`
and `/tmp/engram-memory-tools-spec-77951fd.md`. Standards requested direct command
output-loss coverage. Actual subprocess tests now enforce a zero regular-file
write ceiling and closed stdout pipes for query and evidence. Each returns exact
secret-free OUTPUT_UNAVAILABLE/exit 1. Storage failure leaves no temporary or
destination artifact; stdout failure after evidence publication retains the exact
mode-0600 artifact. All four command tests pass in 4.546 s in
`/tmp/engram-memory-tools-output-failures.log`. No production code change was
needed. Spec requested accurate lint omissions; the report now records both
omissions and the separate passing installed-package/YAML checks above.

After both corrections, root `just fmt` passes in
`/tmp/engram-memory-tools-fmt-3.log` and `just lint` passes with exit 0 in
`/tmp/engram-memory-tools-lint-2.log`. The latter retains the same two documented
omissions; the separate complete package and YAML receipts above cover them.

The unchanged base sync-pause case passed its isolated retry (0.92 s) and twenty
lost-ack/pause pairs (40 passes, fresh database per case) in
`/tmp/engram-image-teaching-sync-pause-repro.log` and
`/tmp/engram-image-teaching-sync-pause-sequence-stress.log`. The original Protocol
failure is not claimed fixed; full unchanged-base retry remains pending.

Both reviewers closed their prior P2 at `e4a69cb764329ff823c804a5499f3f837e2907d3`:
zero unresolved Standards and Spec findings in
`/tmp/engram-memory-tools-standards-e4a69cb.md` and
`/tmp/engram-memory-tools-spec-e4a69cb.md`. The clean package at that source
passes three qualification cases in 3.964 s in
`/tmp/engram-memory-tools-sdk-qualification-e4a69cb.log`. Draft PR234 publishes
the implemented consumer while final gates remain pending.

The first full root run at e4a69cb7 failed after all 185 Homewalk tests passed in
74.895 s. The package check imported its new shared synthetic-query helper under
the root harness's bare Python, which lacks `jsonschema`:
`/tmp/engram-memory-tools-test-e4a69cb.log` (exit 1). The exact package command
reproduced that `ModuleNotFoundError` in 3.551 s in
`/tmp/engram-memory-tools-package-interpreter-red.log`. The harness now runs this
check with the same pinned `uv run --frozen --group conformance --group docs
python` environment as the preceding Homewalk tests. All three package cases
pass in 3.953 s in `/tmp/engram-memory-tools-package-interpreter-green.log`.
This changes only test-harness interpreter selection; the package remains
installed and exercised in an isolated external environment. No dependency is
added and no test or assertion is skipped. The direct traceback/reproduction
established the cause, so speculative hypotheses or instrumentation were not
needed. The existing full root gate is the regression seam for its invocation.
Root fmt and lint pass after the harness correction in
`/tmp/engram-memory-tools-fmt-4.log` and `/tmp/engram-memory-tools-lint-3.log`.
Lint retains the two previously disclosed omissions and supplemental receipts.

## Final fixed-pin delivery evidence

Both review axes close at runtime `a2d7af3d631e153fe48207bc5fd3aa1ac95d5aa1`
with zero unresolved findings in
`/tmp/engram-memory-tools-{standards,spec}-a2d7af3.md`. Its clean-source package
qualification passes three cases in 4.755 s in
`/tmp/engram-memory-tools-sdk-qualification-a2d7af3.log`:

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| Wheel | 180881 | `bc4105ad61c835d28623a0350dbbfe7ea3bdf6a20c7f00e254d6abae8584c210` |
| Sdist | 138905 | `9e66a1ca158b1e983cdb11d7648518fc74db91f672ece90e74f2051f6514abec` |
| Embedded provenance | 14735 | `1cd7dc9b06cc421ca1ef2a62da59f260100e2b8e913bf10e89cf0aafb189270d` |

Artifacts are under `/tmp/engram-memory-tools-sdk-a2d7af3/dist/`, with
`source_dirty=false`. The first full run at this pin passed the repaired package
stage, then failed in the older
`native_installed_client_reconciles_after_receiver_process_restart`: import
phase EVIDENCE_PENDING (2), expected REVIEW_PENDING (3), 62.21 s
(`/tmp/engram-memory-tools-test-a2d7af3.log`). The isolated exact-selector retry
passes in 87.12 s (`/tmp/engram-memory-tools-cold-restart-repro.log`). The cause is
unproven; no production fix is claimed.

The full unchanged-pin retry now passes with exit 0 in
`/tmp/engram-memory-tools-test-a2d7af3-retry.log`, terminal line 76887:
`Foundation test gate completed.` This includes 185 Homewalk Python tests
(75.631 s), three installed-package cases (3.954 s), AppendEvents runtime
conformance, six runtime-login cases, 415 standard PostgreSQL cases, two actual
database-process restarts, 35 projection guards, four-language golden
conformance, and the 256-case property smoke profile with require-pass PASS.
The base's unchanged 4b4cbbe full retry also passes; its earlier sync Protocol
failure remains an unreproduced failure, not a claimed fix.

The image-memory database restart passes in 31.90 s: system ID
`7685000012682510363` and database OID `23460` persist while postmaster start
changes from `2026-09-13 12:45:00.003949+00` to
`2026-09-13 12:45:24.274946+00`. Stop and connection refusal were observed;
retained teaching and evidence reopened without reseeding. The independent
native restart passes in 7.12 s with system ID `7684999931262165019`. Both
owned containers and volumes were removed, as recorded in the full log.

Full-gate omissions are explicit. `tests/persistent_demo.py` runs six cases and
skips `test_real_services_restart_without_replacing_owned_state` because
`ENGRAM_PERSISTENT_DEMO_INTEGRATION` is unset (requires local Docker). The actual
native/image database restarts above are separate evidence. Rust conformance
marks 583 unique binary/test pairs ignored: 457 have a passing execution in the
same full log; 124 Inspector-binary copies of the shared native-mapping source
remain ignored while those exact tests pass in `homewalk_native_import`.
Two independent optional cases remain unrun:
`pinned_original_example_allows_same_byte_input_path_collision` requires explicit
read-only upstream bytes, and `projected_mcap_is_accepted_by_configured_rerun_cli`
requires an official Rerun 0.36.0 executable. The audit with exact log references
is `/tmp/engram-memory-tools-gate-ignore-audit-20260913.json`; it does not relabel
ignored Inspector copies as executed. Earlier lint omissions and supplemental
YAML/package receipts remain documented above.

## Outstanding integration acceptance

The bounded command slice has completed its checks and reviews. A fresh
conversational run is NOT_RUN, as are both Homewalk-owned joint LOOP-A/B cases.
Original producer bytes with synthetic receiver authority do not demonstrate
participant consent, physical capture or empirical model qualification. Positive
observation and identity correction/reversal composition remain separate work.
