# SW-32 six-worker public HUD proposal

Bounded objective assigned by the coordinator: connect the six-worker panel in
VIEWER_AND_ASSETS section 4 to actual canonical responsibility and public native
measurements. This proposal does not implement or qualify the complete SW-32
camera, CAD-overlay, Inspector navigation, performance or visual acceptance.
Shared protobuf/generated bindings remain coordinator-owned and unchanged.

## Existing sources

The registered roster has six active workers C1/C2/A1/L1/I1/S1 and parked spare
C3. `GatewayPresentationFrame` currently contains only time, scene and body
poses. `PresentationSnapshot` adds canonical phase and a bounded admitted event
window. `MissionOwner::read_presentation` reads tasks/resources and events in one
authorized transaction. The UI currently renders body poses and the journal.

Native `World.energy_observation` returns estimated state of charge with error,
pack identity and measured electrical values; it explicitly grants no canonical
transport/eligibility. `mechanism_observation` exposes attached part names and
`carrier_observation` exposes named support observations. A supported part is populated only when the public reading reports
actual support, never merely from its configured part or reservation. Native battery service
has a public status and physical reading. `wear_observation` exposes measured
actuator effort/velocity only; the installed construction tuple does not enable
this wear profile. No health score or lifecycle state should be synthesized.

## Proposed additive contract

Add `repeated PresentationWorkerTelemetry workers = 4` to
`GatewayPresentationFrame`, and `repeated PresentationWorker workers = 20` to
`PresentationSnapshot`. Empty is the legacy producer case and means worker HUD
unavailable, never six synthetic idle workers. Existing v1 presentation remains
readable; no command, observation-verification or authority contract is widened.

Proposed exact message fields (coordinator to assign/freeze canonical wire):

```proto
message PresentationEnergy {
  string pack_name = 1;
  double soc_fraction = 2;
  double soc_error_fraction = 3;
  double voltage_v = 4;
  double voltage_error_v = 5;
  double current_a = 6;
  double current_error_a = 7;
}
message PresentationCustody {
  string attached_part_name = 1;
  string supported_part_name = 2;
}
message PresentationService {
  string execution_id = 1;
  string phase = 2;
  string reason = 3;
}
message PresentationWorkerTelemetry {
  bytes robot_id = 1;
  string robot_name = 2;
  string role = 3;
  bool parked_replacement = 4;
  PresentationEnergy energy = 5;
  PresentationCustody custody = 6;
  PresentationService service = 7;
}
message PresentationWorker {
  PresentationWorkerTelemetry telemetry = 1;
  bytes worker_actor_id = 2;
  string task_name = 3;
  string task_status = 4;
  bytes task_owner_robot_id = 5;
  uint64 assignment_fence = 6;
}
```

Message presence distinguishes observed empty custody from unavailable custody;
missing energy/service similarly stays unavailable. Native service phase is
labeled as a native reading, not canonical completion. Health displays
"Unavailable — no public diagnostic" in this slice, including in fixtures;
there is deliberately no invented health field or green lifecycle state.

Every native reading belongs to the enclosing current native frame time and
exact authenticated run/epoch/configuration. Energy copied from another sample
tick must refuse or be omitted, not relabeled. Role and parked state come from
the frozen profile; IDs/names come from initialized exact bindings. Only public
observation methods are read; no energy_snapshot, private wear, arbitrary model
arrays or module-service initialization on a presentation request.

The Rust publisher joins each exact registered robot to its current canonical
robot-resource owner, then that task's recorded primary owner/status/fence.
This includes peer reservations (C2 on A1's carrier task, C1 on S1's service).
It must not infer current work from the latest journal line or merely retain a
historical assignment after resources release. Empty task fields mean no current
reservation; UNKNOWN remains visibly UNKNOWN with responsibility retained.
Worker actor identity comes from the trusted frozen binding, not a model label.

## Producer, validator and consumer seams

- Python: a read-only telemetry helper called from `NativeOwner.apply`'s existing
  presentation branch, under its same owner thread/time. Read World public
  observations without advancing, refreshing, submitting or initializing a
  controller; disabled/unsupported sensors omit their message. Malformed or
  inconsistent available readings fail closed.
- Rust: `launch_runtime::presentation_frame` binds every native robot/name to
  `prepared.native.robots`; `publish` joins canonical resources/tasks from the
  already authorized consistent `MissionPresentation`. No extra database read
  or write and no new canonical Event is required.
- Publisher/JSON: `stream::validate` rejects duplicate/unknown IDs, excess roster,
  invalid text/nonfinite or out-of-range measurements and inconsistent task
  fields; `serialize` and generated HTTP/schema artifacts preserve optional
  message presence. Native measurements must remain identical when physics time
  is unchanged, while canonical task fields may change only with its cursor.
- UI: `presentation.ts` mirrors bounded decoding/order rules. A new HUD module
  renders exact roster cards using textContent, six active workers plus a
  separately labeled parked replacement, task/owner, estimated SOC with error,
  observed attachment/support and native service phase. It inherits the existing
  whole-stream stale badge and freezes values on disconnect. It does not change
  mission progress or mark canonical success from telemetry.

## Required evidence

Native producer: actual installed-energy observation equality, disabled sensor
absence, true empty versus attached/supported cargo and actual service status;
read-only frame request preserves tick/commands/journals. Canonical projection:
primary/peer reservations, release, UNKNOWN and changed-generation actor binding.
Publisher/UI: missing telemetry, unavailable messages, duplicate/mismatched IDs,
nonfinite/range errors, paused mutation and stale/reconnect cases. Final connected
headed run must show the real six-worker roster and energy changes with exact
source/config pins; synthetic UI fixtures alone do not close the slice.

## 2026-09-18 WIP preservation checkpoint

The coordinator requested preserving this unfinished branch while the separate
scripted concept presentation proceeds. Branch: `task/SW-32-six-worker-hud`;
base: `a8eddc447ef618863de7c5c6d50acd29b108cd1b`.

This checkpoint retains the worker decoder/order rules, HUD module and styles,
viewer wiring, focused worker tests, and the proposal above. It is **not integrated**
with `task/SW-32-worker-telemetry`; the generated wire in this checkout remains
unchanged. Producer/consumer validation and end-to-end behavior remain pending.
The related wire branch has coordinator-reported unresolved Rust compilation
and C1 state-of-charge test-literal failures. No SW-32, visual, physical/LIVE,
hardware, safety, or campaign acceptance is claimed.

The selected diffs were inspected and a targeted high-signal secret scan matched
no selected file. The local `ui/swarm/node_modules` symlink and runtime artifacts
are excluded. No implementation code was changed for preservation. Tests,
`just fmt`, `just lint`, `just test`, connected GPU browser qualification, and
formal implementation review were **NOT_RUN** in this checkpoint pass. Resume
with wire integration, contract reconciliation, required checks, and actual
connected browser evidence before treating this proposal as delivery. No merge
or PR is authorized by this checkpoint operation.
