# Service worker scope and authored stand deployment

The native service controller now checks the actual S1 tool and completes the
existing authored stand command before beginning its contact dwell/latch. The
public concurrent exchange regression and occupied-S1 refusal pass on this
correction. Earlier WIP failures below remain part of the record. This is a
bounded native component correction; independent review, remaining compatibility
review and integrated root gates are still required.

The original-start native run at `ea470304` completed three base parents and
85 original construction stages before battery departure became UNKNOWN at
tick 477900 with `SERVICE_TOOL_NOT_CLEAR`. A1 was legitimately holding
`solar-02.base`; the public S1 reading reported no attached part. The exact
negative, retained World boundary and 106 source hashes are archived in
`tests/swarm/full_material/evidence/v11-precorrection-service-scope/`.

SW-21 requires reserving "S1, bay, recipient, compatible charged pack and empty
cradle". Both native service admission and departure instead tested whether
_any_ robot had an attachment. The ranked hypotheses were an overbroad attachment
scope, stale S1 custody, or physical interference. Actual public S1 readings and
the retained attachment map ruled out stale S1 custody; the error branch itself
identified the global condition. The fix changes exactly two conditions to
check the already fixed service worker S1. All pack compatibility, recipient
cargo, stand support, contact, latch, isolation, postcheck and finite motion
guards remain unchanged. This changes no tuple bytes, geometry, force, speed,
deadline, policy, schema or canonical success rule.

The public World regression performs a real pickup before the mobile exchange.
The initial existing combined-v1 fixture used its commissioned A1/L1 starts and
original loose panel: it reproduced `SERVICE_TOOL_BUSY` in 85.954 seconds. With
the two-line fix it reached departure, then hit the separate physical guard
`SERVICE_STAND_LOST` in 140.266 seconds. That failure is retained, not labeled
green or removed by changing a threshold.

The second fixture uses full-v11 components, original 28-part stock and service
geometry, with only A1 commissioned at the already authored rack-base pickup
pose. It performs real single-arm pickup; there are no attachment or pose writes
after World creation. Its original global condition reproduced
`SERVICE_TOOL_BUSY` in 76.079 seconds. With the scope correction it reached
replacement placement but failed `SERVICE_STAND_LOST`, observed at tick 33200,
in 126.922 seconds. The occupied-S1 negative uses the existing public BatteryService component seam,
actually picks up a spare with S1, and proves admission still refuses before old
pack latch or energy changes; it passed in 1.658 seconds.

At `6e6835f2` the checkpoint was explicitly WIP: the concurrent regression
remained RED on stand support. A read-only per-tick contact probe investigated
that separate physical failure; no bounds or geometry changed. A fresh
original-start run on that exact scope correction was separately authorized as
bounded diagnostic evidence. Earlier frozen `ea470304` and `187dac1a` Worlds
are not patched, reset or reclassified.

The evidence directory `tests/swarm/mobile_service/evidence/worker-scope/`
retains exact logs and both fixture source versions. Scoped Ruff and diff checks
are recorded with that checkpoint. Root fmt/lint/test, independent review and a
complete concurrent physical positive were then pending. That checkpoint was
not merge-ready. No checkpoint here claims full-demo acceptance or performs a
LIVE/provider call or operative activation.

## Corrected-source original-start reproduction

The separately frozen `187dac1a` run, including the finite sensor corrections
and terminal transport identity fix, reproduced the same service departure
error at tick 477900 in 1747.879 seconds. It completed the same three base
parents and 85 native construction stages from original starts. Public S1
again had no attachment; A1 held `solar-02.base`, and the stand reported
603.527 N with its latch active. All 106 inventoried source files were
reverified unchanged. Exact raw bytes, the script, source inventory, public
observations and presentation snapshots are retained under
`tests/swarm/full_material/evidence/v11-corrected-service-scope/`.

The failed World remains paused at that boundary. A new original-start
diagnostic runs in a separate checkout frozen at `6e6835f2`, retaining the
commissioned stand failure as unresolved and without changing physical bounds.

## Stand-contact diagnosis

The all-exchange per-tick probe isolates the first failing state at tick 33103:
all eight C1/stand contacts disappear after carrying 503.664 N at tick 33102.
The latch remains active, recipient position error is 0.288 micrometres and
speed is 0.00000280 m/s. The unchanged guard then records UNKNOWN at tick 33104.
The initial probe's capture window began too late and is retained as an
incomplete diagnostic. Exact scripts, raw logs and contact windows are in
`tests/swarm/mobile_service/evidence/stand-contact-diagnosis/`.

This is real native contact loss, not an attachment-scope or force-summing
error. The next ranked hypotheses are early stand target freeze, a local pack
placement impulse, and a forward-stage cache difference. The stand controller
stopped its ramp at 0.003400 m after the ready dwell, before the declared
0.003600 m target; the post-failure stand joint rebounded at 0.04535 m/s.
These are measurements, not proof of a fix. A further read-only trace captures
stand motion and the internal bounded pack-placement phase. No geometry,
profile, support threshold, force limit or physical control is changed here.

The finer replay reproduced the same first contact loss at tick 33103 in
94.864 seconds after admission. The manipulation phase stayed `LOWER`, ruling
out a release transition at that instant. Stand position was 0.002000276 m,
velocity -0.00002626 m/s and effort 699.888 N while its commanded target was
still 0.003400 m. The trace is retained beside the earlier diagnostic. A
separate experimental checkout tests completing the already authored target
before the stand dwell/latch; it does not modify this frozen source or the
original-start run and is not yet a correction or qualification claim.

## Authored-target correction and public regression

Completing the already declared 0.003600 m stand command before its existing
ready dwell/latch resolved the isolated failure: native exchange completed at
tick 43803, 165.845 seconds after admission. The correction adds only this
deployment prerequisite. The 0.002 m/s command ramp, 0.004 m travel, 1000 N
force limit, all contact/support guards, profile bytes and original command
deadlines are unchanged. It does not tune a physical constant or change a
declared trajectory contract; source/candidate implementation identity changes.

The original public World regression then passed together with the actual
occupied-S1 negative: 2 tests in 167.354 seconds. A1 kept the original rack base
throughout S1's real exchange. The recipient departed 0.798597 m on the
replacement, the removed pack's accounting remained exactly unchanged, and
exact command retry retained the final result. Raw logs, diagnostic and source
pins are in `tests/swarm/mobile_service/evidence/worker-scope-final/`.

The remaining compatibility run passed 3 tests in 214.098 seconds: actual
postcheck latch/contact and departure stand-contact negatives, plus the original
full-profile admission-5780 positive. The separate original-start `6e6835f2` diagnostic
continues on its earlier scoped-attachment source without the deployment change.
Neither run is relabeled as canonical service or full construction acceptance.

The separate full-pipeline diagnostic reproduced the original failure at tick
33104 in 143.269 seconds after admission. Its terminal status and all 80
recorded contact/stand/public-sensor samples are exactly equal to the cached
pipeline. This rules out the cache in this reproduction. An earlier callback
installed before model compilation failed setup with a native binding exception;
its script and empty stdout are retained, and no physics result is inferred.

The existing anchored exchange, service energy and stand energy suite also
passed 9 tests in 16.410 seconds, for 14 scoped tests across the three runs.
Root `just fmt` passed; its only additional changes normalize receipt JSON
layout, preserving all compressed raw logs and their hashes. Production and
all seven full-v11 profile-file hashes were rechecked unchanged after formatting.
Scoped Ruff, secret scan and diff checks pass. Independent Spec/Standards review
is requested on the frozen implementation. Root `just lint` and `just test`
remain for the integration owner; no integrated or canonical acceptance is
inferred from these native results.

## Source identity closure

The native implementation cut now explicitly includes `battery_service.py`
and `batteries.py`. The service's own checkpoint source hash remains; the new
entries also bind those files before a service controller is instantiated.
The focused identity test was RED on the omitted controller entry, then passed
after adding both paths. It copies actual sources to an isolated temporary
package, modifies each file separately and verifies the aggregate source hash
changes while every other source entry remains exact. It never mutates an
active checkout or bypasses checkpoint validation. Previous-source cut
compatibility is explicitly not claimed. Newer proximity, generation, storage
and carrier entries must all be preserved during integration.

## Combined integration and original-start prefix

The isolated integration at `252987b883431b36cf4123e3dd5bf9f15bd3f3fb`, based on
`38ef76c79564aa2d395652d3b06519eb20c03931`, preserves the generation and proximity
checkpoint source entries and adds only the two reviewed battery sources. Its
independent `origin/main` and all four gate base references are pinned to that
base. Both independent review axes closed this composition without new findings.
Thirteen actual worker-scope, source-identity, generation-transition and stored-cut
checks passed in 205.677 seconds (207.69 seconds wrapper). `just fmt` passed in
7.67 seconds with a clean tree; `just lint` passed in 169.42 seconds. Exact logs
and source/environment pins are in `worker-scope-integration/receipt.json`.
The final full-root test remains pending. The separately reviewed fixture-only
Homewalk ordering repair `60f2726e` is included before that final gate; it changes
no native service or physics source.

A separate immutable original-start run on the earlier `6e6835f2` occupancy fix
has now completed four construction parents and 91 stages through tick 549700:
`rack-01.base`, `rack-02.base`, `solar-01.base`, and `solar-02.base`. The actual
battery exchange was admitted at tick 443100 and first observed completed at
491600 while construction continued with A1 holding its own part. C1 departed
0.798603966 metres, the replacement had an active aligned latch and 71.088159 N
contact, and the old pack retained its isolated accounting in the depleted
cradle. Original stock poses, energy and custody were never reset. The original
run continues unchanged after this exact append-only prefix; its later results
are outside this snapshot.

`tests/swarm/full_material/evidence/v11-four-parents-service/receipt.json` records
the five lossless, raw-secret-scanned prefix artifacts and all 106 verified source
pins. This run does **not** contain the later authored-target completion fix;
that fix has the separate component and integration tests above. Four native
parents and one native service exchange are not full construction acceptance:
canonical Outcomes and the independent final-goal evaluator were not run in this
qualification harness. Raw native accounting is private diagnostic evidence,
never an agent input. No prior-source checkpoint compatibility is claimed.

## Full-root failure and continued native route

The published integration `eeb90e63` passed final formatting (5.88 seconds) and
lint (69.18 seconds), then `just test` failed after 201.62 seconds. The Homewalk
source-closure test correctly rejected the stale hash for the separately reviewed
`homewalk_bounded_manifest.rs` helper. This is an integration omission, not an
unrelated baseline failure. Running the owning
`python3 tests/homewalk_demo/generate_manifest.py --write` changes exactly that
one hash; the original status and all other 739 entries remain unchanged. The
source-closure regression then passed in 0.050 seconds (0.10 seconds wrapper).
The resulting manifest SHA-256 is
`a7503e94598ce35b40ac03e345cdf118927c0d4e6c99ab71ace2e25ff7545077`, identical to
the independently regenerated carrier integration manifest. Original RED and
GREEN logs are retained in `worker-scope-root-gates/receipt.json`. Corrected
full-root gates remain pending; native production hashes are unchanged.

The unchanged original-start `6e6835f2` run continued to five native construction
parents and 114 completed stages. It then stopped at tick 683700 on
`solar-04.base-s04-A1-navigate`, with `CONTACT_DETECTED` retained from tick 683660. Native wall time was 2475.626 seconds. The fifth completed parent was
`solar-03.base`; battery service remained completed. The World is paused, with
no post-failure movement or reset. The responsible contact pair is not claimed
from the later terminal sample, which no longer contains non-support contacts.
The full exact source-verified negative and progress prefix is retained in
`tests/swarm/full_material/evidence/v11-five-parent-contact-negative/receipt.json`.
The earlier four-parent prefix remains immutable. Canonical and full-goal
acceptance remain unqualified.

## Corrected root environment attempts

The fixed `1998829e` full gate passed the previously failing Homewalk source
closure, then failed after 216.24 seconds because the offline package test
could not resolve locked `blake3==1.0.9` from its cache. The existing locked
native-import wheelhouse supplies that dependency. An initial manual check
omitted the package integration enable flag and reported three tests with one
skip; it is retained as a skipped check, not qualification. With the enable
flag and wheelhouse explicitly set, all three package tests passed in 6.699
seconds (6.81 wrapper seconds).

The next unchanged-source full gate progressed for 359.36 seconds, then refused
a generated `authorization_pb2.cpython-312.pyc` under `gen/python`. The generated
cache was moved intact outside the checkout, and its byte hashes are retained.
A further full gate runs with `PYTHONDONTWRITEBYTECODE=1` and the same existing
wheelhouse. No source, lockfile, assertion or generated contract changed. Its
result is still pending here. Complete original logs, the explicit skipped
manual attempt and both environment failures are under
`worker-scope-root-environment/receipt.json`; all text was secret-scanned before
lossless compression. The native component results remain attributed to their
original fixed sources.

## Complete bytecode-disabled root result

The unchanged `1998829e` root run with the existing wheelhouse and bytecode
disabled finished with exit 101 after 3,331.83 seconds. The
`engram-core --test homewalk_native_consent` target passed ten cases and failed
`actual_collection_endpoints_match_independent_complete_document_hashes` and
`every_present_version_guard_rejects_independently_rehashed_unsupported_records`
on independent document hashes. The exact original 2,130,537-byte log is retained
losslessly under `tests/swarm/mobile_service/evidence/worker-scope-consent-root-failure`.
The consent fixture is being diagnosed separately; this source has not passed
full root gates, and this document-hash failure is not evidence of a physical
service failure. No source changed during the run and no repeated root run is
claimed after this result.
