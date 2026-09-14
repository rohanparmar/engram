# E-05: Native HUMAN identity correction and installed client

Status: implementation candidate published in [draft PR245](https://github.com/rohanparmar/engram/pull/245);
the native SAME-to-UNRESOLVED slice has terminal root-gate evidence and both
independent reviews. The complete integration remains unverified.
Branch `task/E-05-homewalk-identity-correction-20260914`,
base `9cd0d19f225fbc1b6005b88c65c18f6eac13c5af`. The user-assigned Engram
integration objective and [campaign approvals](../campaigns/persistent-memory/APPROVALS.md)
authorize this bounded slice despite M2-010 and its M2-001/M2-009 dependencies
remaining TODO. This report does not change their acceptance status.

## Implemented behavior

An already admitted, separately signed HUMAN `HomewalkReviewReceipt` can
reverse an original native SAME mapping to UNRESOLVED. The public operation is
`POST /v2/homewalk/imports/{import_id}/identity-reviews/{review_event_id}`,
with an empty body, current IMPORT capability and the existing
`engram.homewalk-identity/v1` contract header. Its binary result is the existing
`HomewalkEntityMapping`. Exact setup and SDK arguments are maintained in
`specs/homewalk-demo/v1/native-import-client.md`, under "Native identity review
consumption", and `api/homewalk-import-v2.openapi.yaml` at the repository root.

The receiver reopens the immutable original import, actual source material,
MODEL assessment, current consent and separately authenticated HUMAN review.
It preserves the observed Entity and original import command/receipt, appending
the canonical Split, new hypothesis/resolution and signed mapping effect in one
transaction. Existing Entity/IdentityWorkflow owners and the approved bounded
[correction composition](../rfcs/proposed-atomic-identity-correction.md) remain
authoritative. Prior Events, evidence, probabilities and Claims are not rewritten.

The correction's HUMAN Event must retain the exact original MCAP selector. The
reader validates its original signed wire, normalization index, canonical
Segment, admission parents and Event-to-Segment association. The Split must name
that exact Segment; substituting a different valid Segment is denied. A retry
cannot recreate a missing association in an existing normalization. The shared
normalization reader and writer now use the same existing-state validator.

Retained HUMAN Events are reopened under their originally admitted full schema
registry. Reconstructing a single-entry registry changed its admission identity
and rejected valid retained reviews; the fix preserves the original registry,
exact payload family and wire bytes.

The installed Python operation is
`engram.homewalk_identity_client.consume_native_identity_review`. It requires
the new review payload and original mapping as caller expectations, checks
response correlation, and returns immutable bytes with a fresh typed mapping
view. It reuses the current loopback transport, deadlines and typed failures.
No automatic retry or authority-bearing result cache is added. The existing
mapping shape validator is shared with import receipt validation.

## Observed validation

The narrow receipts and full logs in this section are retained in the verified
[narrow evidence archive](../campaigns/persistent-memory/evidence/native-identity-correction-narrow-20260914.tar.gz)
and its [manifest](../campaigns/persistent-memory/evidence/native-identity-correction-narrow-20260914.manifest.json).
The archive contains 24 terminal runs and 61 individually verified files;
SHA-256 `e2ca2fa205a98e978457bc6d7013229f9d1f7aa25ef6143b37dbf3738c4968c2`.
Every run records its exact command, HEAD, working-source digest and log digest.
Source remained unchanged during each recorded run. These are staged WIP checks,
not a substitute for the final root gate or Homewalk-owned acceptance.

| Check | Observed result |
| --- | --- |
| Native canonical correction after retained-registry repair | PASS, 115.136 s |
| Public HTTP correction, immutable import, exact retry and controller revocation | PASS, 85.072 s |
| Missing HUMAN association on read | RED 72.638 s; GREEN 91.314 s |
| Retry must refuse missing HUMAN association without repair | RED 73.039 s; GREEN 76.487 s |
| A different valid Split evidence Segment must be denied on read and retry | RED 71.761 s; GREEN 83.313 s |
| Ten PostgreSQL normalization/correction regressions, including concurrent normalization | PASS, 541.529 s |
| SDK response binding, local input binding and exact retry/current denial | Separate RED/GREEN loops; three final test cases PASS in 7.206 s |
| SDK package source inclusion | RED 0.167 s; GREEN 0.134 s |
| Installed SDK and actual configured receiver journey | Initial failure 76.630 s; PASS 70.359 s after package inclusion |
| Complete Homewalk Python regression | 216 tests PASS, 96.071 s |
| Restart selector guard | RED 4.680 s; all ten ownership checks GREEN 0.135 s |
| Actual PostgreSQL and receiver restart with installed SDK | PASS, 79.043 s |
| Ownership checks with a Docker refusal stub for mixed selectors | Ten tests PASS, 0.137 s |

The installed journey first admits the signed review through the public review
route. A relay drops the real receiver's response only after commit; the first
SDK process emits no success bytes and reports unknown outcome. A fresh process
retries the same import/review IDs and recovers the exact committed bytes. Another
fresh process does the same after the receiver's PID changes. The original import
receipt is still byte-identical. The controller-revocation variant returns 403.

The dedicated database variant additionally observes PostgreSQL stopped and its
loopback endpoint refusing connections. After restart, its postmaster timestamp
changes while cluster identifier `7685463791302578203` and database OID `23490`
remain unchanged. The installed client recovers the same correction without
reseeding. Revoking the HUMAN REVIEW grant returns 403 with empty client stdout
and unchanged canonical inventory. The original import remains REVIEW_PENDING;
no accepted Belief or qualified physical observation is claimed.

The initial installed test reached public review admission, then failed because
its child did not produce the expected typed result. A separate package staging
RED proved that the new SDK module was absent from the distribution. Adding that
canonical module to the existing builder made both package and actual receiver
journeys pass. This is not recorded as a receiver qualification defect.

## Root-gate preparation

The first root format run passed in 5.123 seconds; formatting after the production
lint repairs passed in 4.529 seconds. Root lint exposed two invalid MkDocs links
(37.606 seconds), then seven production Clippy findings (253.248 seconds), then
eight findings in correction tests included by Inspector (192.202 seconds).
The documentation now uses repository paths for files outside the published docs.
Explicit imports, a paired predecessor mapping argument, a simpler equivalent
boolean and removal of a redundant struct default address the production findings.
The long owner transactions and two complete acceptance journeys carry local,
reasoned length exceptions, following the adjacent canonical-owner convention.
Boxing the shared fixture preparation future fixes the oversized test futures
without changing their assertions.

The targeted command
`cargo clippy -p engram-inspector-api --all-targets --locked -- -D warnings`
passes in 59.446 seconds under the managed toolchain/dependency environment.
The exact six terminal commands, receipts and logs are retained in the verified
[preparation archive](../campaigns/persistent-memory/evidence/native-identity-correction-review-preparation-20260914.tar.gz)
and [manifest](../campaigns/persistent-memory/evidence/native-identity-correction-review-preparation-20260914.manifest.json):
12 files, SHA-256
`97b1b36b87c62b41d9145f0ccfd481ddafeac44495c0a1fbffe052751920e7cd`.
The initial candidate was committed with DCO as
`fc52efdbe89f3036558e3c3f925fbc2ae333ec3f` and published in draft PR245.

## Independent review and follow-up

Both independent review axes used fixed HEAD `fc52efdb` against base `9cd0d19f`.
The [separate reports](../campaigns/persistent-memory/evidence/native-identity-correction-review-fc52efdb.md)
record Standards: zero hard violations and one optional P3 naming improvement;
Spec: zero actionable findings within this slice. The follow-up destructures
the current mapping result into named state, identity and hypothesis bindings.
The original review reports remain intact, including their pending-gate caveats.

Root formatting before the candidate commit passed in 4.554 seconds. Clean-source
root lint at `fc52efdb` exited 101 after 279.702 seconds on two oversized futures
at the installed receiver/database test entry points. Both entry points now box
their journey future, preserving every acceptance assertion. Complete workspace
Clippy, `cargo clippy --workspace --all-targets --locked -- -D warnings`, then
passed in 796.881 seconds with unchanged source during the run. This workspace
result does not replace the required complete `just lint` or `just test`.

The four terminal runs and both original review reports are retained in the
verified [follow-up archive](../campaigns/persistent-memory/evidence/native-identity-correction-review-followup-20260914.tar.gz)
and [manifest](../campaigns/persistent-memory/evidence/native-identity-correction-review-followup-20260914.manifest.json):
10 files, SHA-256
`b9db14735065cc60a9465eedd3ab83b1e3521ed8f4f0def9402f96088fdeff68`.

The initial private SDK package was built from clean `fc52efdb` in 0.182 seconds;
all 65 selected source files and packaged bytes were verified. Its wheel SHA-256
is `c85e41f16dd450d07ab10d711f35e6fba9e1277c09fa18e8df61b7100bd9997f`,
and source distribution SHA-256 is
`81eef2df1f1011c53ff5a55218e80b167f851103276efcf152d3e1979c734e1a`.
PR245 supplies executable setup and public correction calls. These are historical
initial-candidate identities; the published follow-up identities and terminal
checks are recorded below.

## Published follow-up and terminal full test

The published runtime and SDK source is clean
`38f92e58bb6f909eccc9ab1a1cdcc9f7221f510f`. Independent review of this
fixed follow-up against `fc52efdb` found Standards: zero hard violations and
zero open smells; Spec: zero findings. The earlier optional P3 is resolved.
The original reports remain verbatim in the final archive, including their
historical pending-gate caveats.

| Check | Observed result |
| --- | --- |
| Root `just fmt` before the follow-up commit | PASS, 4.516 s; exact staged source unchanged during the run |
| Root `just lint` at clean `38f92e58` | PASS, 510.291 s; source unchanged |
| Private package build at clean `38f92e58` | PASS, 0.193 s |
| Root `just test` at clean `38f92e58` | PASS, 11026.553 s; exit 0 and identical clean before/after source |

The full command was
`./scripts/mise.sh exec -- uv run --frozen --group ci --group docs --group conformance just test`.
It finished at `2026-09-14T23:10:11.049572+00:00`, with final marker
`Foundation test gate completed.` and log SHA-256
`71b6b0ea5840b32806fb15804dd6ccaf1274522c4bd47a0a13098321a6961eff`.

The full run includes 435 exact site-ledger passes,
35 fresh-database projection cases,
216 Homewalk Python tests, installed-package integration, original personal
sealer-export and frozen-reader opt-ins, telemetry, conformance and property
checks. All five dedicated database-process restart cases pass. Four emit JSON
proof records; the personal-correction case checks the same outage/restart
helper while libtest captures its successful stdout. Its exact PASS and owned
container/volume removal are retained in the full log.

One separate persistent-demo real-services unittest was skipped because
`ENGRAM_PERSISTENT_DEMO_INTEGRATION=1` was not selected. The run also reports four
skipped mise lock platform entries. Neither is counted as exercised acceptance.

The Rust workspace sweep also marks 616 test entries
ignored. The archive lists every target, test name and reason and separately
records whether a same-named PASS occurs elsewhere in the full run. That matching
name does not claim execution of the ignored binary. There are
145 distinct ignored names
without a matching PASS in this log, including standalone original-source probes.
The configured personal-input journeys above were separately exercised.

The configured native-identity journeys build and install the client in a private
virtual environment. Their SDK subprocess clears its inherited environment and
runs from the installation directory. The separately retained publication build
supplies these artifact hashes; no per-test wheel byte identity is claimed:

- Wheel `engram_native_import_client-0.1.0.dev0-py3-none-any.whl`: SHA-256
  `8c384f98919bd752a82ac2ddf47cfc1786bc963fd3955e8860e7b99f4c70ffc6`.
- Source distribution `engram_native_import_client-0.1.0.dev0.tar.gz`: SHA-256
  `c85c7a8346274973a9d6c4bf9866d5e5f05c3a543c923ce1fc240659853de45a`.

The 65 selected source files, 61 runtime wheel entries and 64 exact source
distribution entries were verified. The source distribution's project TOML is
format-only different with identical parsed settings. Embedded provenance names
the clean source commit. API SHA-256 remains
`d36f1e345e4f7623a6500cded6e59bbe62f00ce6a0e1f0dac22b5bb39958745f`.

The verified [final evidence archive](../campaigns/persistent-memory/evidence/native-identity-correction-final-38f92e58-20260915.tar.gz)
and [manifest](../campaigns/persistent-memory/evidence/native-identity-correction-final-38f92e58-20260915.manifest.json)
retain 31 individually verified files, including full logs,
receipts, configuration, independent reviews, package artifacts/provenance and
owned-resource evidence. Archive SHA-256:
`bf183cf028e6c5bf33dc3a3ae6c54970f54704fd8a330e155b51f15d9e2689db`.
Historical preparation records retain the status observed when they were made.

Cleanup followed the terminal gate and ownership watcher. All
50 recorded containers were absent;
5 recorded volumes were already absent and
45 unused anonymous volumes were removed after checking
their creation identity, labels and lack of references. Known named restart
volumes were verified absent and were not deletion targets. Bind mounts and
unrelated resources were preserved. No additional worktree was created.

This closes the full-root evidence gap for the published native reversal slice.
The exercised inputs remain synthetic, including the actual sealer-produced
synthetic export. It does not establish physical observation qualification or
Homewalk-owned joint acceptance. The source/SDK pin remains `38f92e58` when
terminal evidence documentation is added.

Measured clock/frame/quality and model-qualification reports have not been
supplied for this Homewalk configuration. Physical observation acceptance
remains open pending those inputs; receiver and identity implementation continue.

## Terminal documentation checks

The documentation follow-up changes only this report, the append-only ledger,
the client guide, its generated manifest hash and two evidence artifacts.
The 677-file contract manifest check passes in 0.099 s;
root `just fmt` passes in 5.014 s and `just lint`
in 633.492 s. Formatting normalizes the evidence
manifest without changing its parsed contents; the archive bytes remain exact.
The lint run leaves its source unchanged.

Exact receipts, configurations and logs are retained locally under
`/Users/rohanparmar/Documents/Codex/engram-validation-20260915/native-identity-final-delivery-38f92e58/documentation-checks`.
Lint log SHA-256: `0597b9bcdf146be3938c099c5a248de2a6d65ae4f8d837850b6d919f60d0abfd`.
The full test was not repeated for this documentation/evidence follow-up;
Git comparison against `38f92e58` proves runtime, API, schema, tests and SDK
sources unchanged. The terminal full-test evidence above remains the applicable
runtime validation. This final check record is appended after those checks.

## Compatibility, safety and provenance

The change adds one local HTTP operation and Python decoder/client using existing
protobuf contracts. No historical migration, generated binding, stable EMP
release, schema version, retention rule or consent policy changes. Unsupported
transitions remain typed refusals. Controller authentication precedes path/body
interpretation; current HUMAN REVIEW, source, evidence and consent are rechecked
before commit. A response grants no later read or evidence permission.

The package remains private `engram-native-import-client` version `0.1.0-dev.0`,
using existing pinned dependencies and their existing provenance. No dependency
or model weight was added. Tests reuse the repository's synthetic native fixture
and recorded model assessment. Fresh processes exercise public HTTP/SDK calls;
dedicated negative fixtures corrupt only owned disposable databases and restore
guards before invoking the public consumer.

Each observed test resource was retired after terminal evidence. The mixed-
selector RED created an ordinary disposable database before the missing selector
was registered. Its exact anonymous volume was recovered from Docker unmount/
destroy events and creation time, then removed after container absence and zero
references were verified. The unit test now shadows Docker with a refusal stub
so a future regression cannot create resources. The actual restart case uses
the existing labelled ownership protocol and verifies container/volume removal.

Only the main Engram checkout remains. Before SDK work, all 26 then-changed files
were archived and verified in the private `engram-validation-20260914` checkpoint.
No Homewalk-owned code or paused phone state was changed. The acknowledged
producer tuple remains `3def75f / 29ffae6 / 58e01bc`; the producer handoff still
has no actual HUMAN teaching or joint LOOP-A/B PASS.

## Remaining work

- Complete further correction cycles, alternative-target corrections and the
  remaining hostile-history validation. Multiple mappings per correction import
  and CONFIRM_NEW correction remain unsupported by this candidate.
- Implement positive scoped observation qualification and observation reads.
  NativeQualificationUnavailable and ModelQualificationUnavailable remain;
  configuration hashes do not supply empirical clock/frame/model evidence.
- Obtain Homewalk-owned joint evidence for real producer input, arbitrary
  object/place teaching, second observation/history, exact evidence, ambiguity,
  corrections/reversals, revocation and a fresh conversational consumer.

The previously published image-history full test at `d56999c0` does not qualify
this native correction implementation. The complete integration goal remains
active and unverified.
