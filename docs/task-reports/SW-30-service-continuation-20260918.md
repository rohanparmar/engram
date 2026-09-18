# SW-30 private mobile-service continuation component

This extends the reviewed native-only codec with an explicit new local format,
`EGSWCON2` / `engram.swarm-demo/native-continuation.v2`. The trusted owner calls
`export_service_world(world)` on the sole World thread and supplies its trusted
digest and exact fresh constructor to `restore_world`. The existing v1 export
still refuses service. Older gateway/private formats cannot be promoted into a
supported cut, and exact source identity intentionally prevents cross-revision
restoration.

The new closed capsule retains the original mobile and exchange commands,
accepted clocks, phase/stage, dwell and drive integrator, current/fork execution
references, both journals, original pack snapshots and powered postcheck readings.
It preserves energy isolation and external supply accounting, installed pack
mapping and thermal state. Existing native integration/model, constraints,
manipulation history, grasp attachments and controller targets are retained by
the common codec. Rebinding reconstructs model IDs and shares the restored
World's manipulation and energy instances; derived forward caches are cleared.
It does not issue replacement commands or reset an accepted deadline.

Decoding requires exact original service pack/lift payloads and active execution
references, matching service clocks/journal tails, required original pack
snapshots and phase-specific isolation. It rejects a missing/foreign reference,
unrelated same-prefix active command, missing journal or accounting record.
Service and observation helper sources are explicitly bound to the cut identity.
The existing exact source/configuration/engine/model/clock/hash/type/length and
numeric checks remain in force. Docking, module repair and unrelated active
manipulation remain unsupported.

Actual development evidence includes an original mobile-service-v2 exchange
with body-mounted packs and installed energy. A cut during old-pack manipulation
continues the same command through replacement connection, powered lift
postcheck and departure. The expanded test re-cuts at 14 observed exchange and
departure phases. Original/restored status, journal/accounting data and original
key retries agree. Public service readings and private evaluator qpos/qvel agree
within absolute 1e-8 and zero relative tolerance; exact energy snapshots and
energy observations agree, including isolation's telemetry refusal. Actual early
cancellation remains UNKNOWN after restore; its original command/cancel retries
are unchanged and public service reading still refuses recovery-required state.

The initial four-case expanded run passed in 50.533 seconds. Deleting the powered
postcheck record then produced an actual admission RED (32.854 seconds); required
start/paired measurements and clock validation yielded four PASS in 49.900
seconds. Final finite-measurement/empty-journal guards and the additive mistyped
measurement assertion await the clean full rerun at this source freeze.
Development REDs and intermediate errors remain in the
packet: missing implementation, mobile-versus-exchange journal shape, a test's
incorrect isolated-telemetry expectation, missing references/journals, missing
pack snapshots/accepted clock and a misbound current reference. Each result is
scoped to its observed source state; these development runs had no complete
prelaunch source inventory and are not clean-source qualification.

Reproduction:

```sh
PYTHONPATH=.:python:gen/python PYTHONDONTWRITEBYTECODE=1 \
  python -B -m unittest -v \
  tests.swarm.restart_full.test_native_continuation \
  tests.swarm.restart_full.test_service_continuation
```

No simulation/controller/geometry/bound, public protocol, generated binding,
dependency, policy or existing runtime/API/gateway path changes. Private MJB,
numeric state arrays and complete checkpoint payloads are not published. Public
evidence contains test logs and source identities only. Root formatting passed
in 9.181 seconds on final production (later documentation and the additive test
assertion are formatted separately). Final independent reviews and combined root
lint/test remain pending; the coordinator owns the
aggregate gates rather than duplicating them on this isolated branch.

This is not complete SW-30 acceptance. The original task and INTERFACES section 8
still require coherent durable database/native watermark and report cursor,
effect checkpoint publication ordering, new boot/fences and rollback-behind-
Outcome protection. Docking/module servicing and full mission restart remain
open. No authority is created, no database Events are written, and no LIVE or
provider call occurs in this component.

## Review-driven completeness correction

Clean `232a6e72` passed all 15 native cases in 189.064 seconds (191.112-second
wrapper), with 592 unchanged before/after source pins. Independent review then
reproduced admission of a servicing cut with its active mechanism map removed.
This passing run is retained as pre-fix evidence, not final closure. Further
actual negatives exposed omitted attachment/latest maps and omitted completed
postcheck peak/return pairs: five refusal assertions failed in 49.306 seconds.
An earlier test-edit error repeated active-map deletion under attachment/latest
labels; that attempt is retained separately and does not establish their coverage.

The correction requires the exact active set implied by nonterminal service
histories, retains each participant's latest accepted mechanism identity, and
matches S1 attachment identity to actual native pack grasp latches. Existing
terminal phases remain terminal. POSTCHECK_RETURN requires retained peak evidence;
COMPLETED requires both peak and return measurements. The actual four-case suite
passes in 50.007 seconds, including all 14 phase re-cuts, preserved cancellation
UNKNOWN and each independent omission refusal. A clean final full rerun remains
pending. The common v1 codec/dynamics remain unchanged by this correction.

The second root formatter initially refused a shortened baseline environment
value after 3.040 seconds; its corrected full-SHA run passed in 5.295 seconds.
All original logs, the independent review probe and clean232 source inventories
are losslessly archived. No private checkpoint payloads are included.

## Fixed-source qualification

Clean `ead49bca87aa18f70e616fd64b866fc194c78d62` passed all 15 native
continuation tests in 190.630 seconds (192.256-second wrapper). All 592 source
pins agree before and after the run and match that commit's Git blobs; HEAD and
working tree remained unchanged. The exact runner, test log, run metadata and
both inventories are retained with the prior failures in 36 lossless, scanned
raw/stored artifact pairs. Independent Spec source review closed without a
remaining blocker; Standards closure is tracked separately by the coordinator.

This establishes the bounded native v1/v2 continuation component on its fixed
source. Combined root lint/test and gateway/coordinated database/new-boot
restoration remain pending. It does not upgrade the superseded source232 result
or qualify an older gateway cut.
