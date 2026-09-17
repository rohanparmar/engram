# Native gateway qualification — bounded SW-09 slice

This slice implements the actual single-World local host on
`task/SW-09-physics-gateway`. It does not complete SW-09 or G1. The coordinator
owns protocol generation, canonical Decision/outbox/source admission, the Rust
adapter, ledger, root gates, independent review and complete acceptance.

## Current status follow-up

The draft31 producer adds `GatewayReply.status` after each initialized operation
on the single native owner thread, immediately before its boot-relative reply
clock. No simulation step occurs between these captures. The status carries the
current run/epoch/tick, timestep and exact initialized configuration hash. Its
fault bit combines dispatch durability failure, owner failure and stopping.
It is an authenticated private runtime fact, not model input or canonical
Outcome verification. A successful Observe may coexist with a dispatch fault.

Hello and operations without an initialized native world omit status. This
includes journal-only reconciliation after restart: retained original reports
do not imply a restored world or clear safety. Rate-limit/transport failures
outside the owner thread also cannot supply this cut. The trusted Rust consumer
must refuse missing status and check boot/run/epoch/configuration; that consumer
is implemented and qualified separately. The Python `GatewayClient` continues
to expose raw authenticated replies without constructing authority.

The actual-process test first failed because Initialize omitted status, then
passed after the ten-line owner change. It checks native observation and
presentation time equality, advancing ticks and boot-relative clocks, exact
configuration, typed-error status, and absence before initialization and in
Hello. A real OS checkpoint write failure confirms that Observe still returns
public readings with fault set; Reconcile and rejected Grant also carry the
fault. Actual shutdown reports stopping, and SIGKILL/restart reconciliation
retains history while omitting unrestored status. The existing owner-failure
branch is included conservatively but no new injected numerical-engine failure
is claimed by these tests.

All 18 gateway tests passed in 23.128 seconds, including 15 native subprocess
cases, two offline native export cases and one CAS system-call test. Scoped
formatting and lint passed. Receipts 39–46 retain the red, green, failure cases,
complete gateway regression and checks; `tests/swarm/gateway/evidence/` retains
their exact source snapshots in `native-status-20260917.tar.gz` with its manifest.
The canonical draft31 descriptor hash is
`2235570101b6cfd7de01534080f92bfcdfd844356b4db6d1c50a7263d85b5c72`.
Controllers, World, profile, scene, leases, original report clocks and native
terminal-cut behavior are unchanged. Combined root gates, consumer integration,
operative policy approval and LIVE/G1 acceptance remain coordinator-owned.

The implementation base is `3517d69ec09f27f6a113ba411a14436e02db0396`, the local
cherry-pick of the coordinator's draft27 `d27c1d6f` following draft26 `8a73a1df`.
Its predecessor is clean CAD checkpoint `9a0ba83429faa9f6b34add2c64a4aa3baabbb3ec`.
No generated binding, process.v4 fixture allowance, controller, profile, physics
recipe or CAD asset is changed by this slice. The only existing World change is
an explicitly approved private, read-only native checkpoint export.

## Integration boundary

Launch the pinned interpreter with `-B -m engram_swarm.sim.transport
--bootstrap-fd FD`, with `PYTHONPATH=python:gen/python`. Supply one bounded JSON
bootstrap document through an inherited descriptor, then close that descriptor.
The document has exactly `schema_version`, `private_dir`, and `credentials`:

- Version: `engram.swarm-demo/gateway-bootstrap.v1`.
- `private_dir`: existing canonical absolute directory, owned by the effective
  UID and mode 0700. It is also the trusted `artifact_root`.
- Each of one to eight credentials has exactly `name`, `role`, UUIDv7 `actor_id`,
  and a 32-byte `secret_hex`. Keys and actors are distinct. Allowed roles are
  OPERATOR, DRIVER and PRESENTATION. Credentials stay in trusted processes;
  they are never model arguments, argv secrets or canonical Event fields.

The host creates `gateway.sock` mode 0600 and refuses an existing socket path.
The launcher may clean only a socket whose previous owned process is known dead.
The Python client is `GatewayClient(socket_path, credential_name, secret_bytes)`;
construction performs Hello, and `request(operation, protobuf_message,
request_id=optional_uuid7_bytes)` returns a `GatewayReply`. `boot_id`,
`session_nonce` and `hello.gateway_monotonic_ns` are available to the trusted
caller. Closing a client does not stop the world.

Hello checks the kernel peer UID before role lookup. A nonce/HMAC challenge fixes
the boot, session, exact sequence and request ID. Frames use four-byte unsigned
big-endian length plus canonical protobuf, at most 1,048,576 bytes. HMAC matches
the coordinator's draft27 contract. Unknown/noncanonical fields, malformed
frames, wrong MAC/session and sequence replay close the session without echoing
private payloads. Bootstrap and server frame/idle deadlines are 3 s; write drains
are 1 s; client frame reads are bounded by a 5 s total deadline. The host allows 16
sessions and 32 queued requests and processes at most 4 requests per native cycle.

One native owner thread owns the only World/MjModel/MjData and SQLite connection.
It advances 10 integration ticks per 20 ms wall-clock cycle: native 500 Hz integration
and 50 Hz controller updates. Network parsing runs separately. This is bounded
local simulation pacing, not a hard real-time or hardware timing qualification.

## Clock, authority and history

Hello reports nanoseconds elapsed since a fresh UUIDv7 boot. The trusted owner
uses that reading plus a bounded duration to commit the exact SkillCommand.
Operator Grant installs those already committed bytes only when the boot
matches and `now < expiry <= now + duration`. Delivery shortens usable time;
Grant never rewrites or extends a deadline. The gateway checks command scope,
epoch, scene, binding, robot, policy/generation/fence and sorted exact task/robot/zone
resources against immutable Initialize input. It validates the Decision ID's
UUIDv7 form; the trusted owner is responsible for canonical Decision admission
and supplying the exact committed command. The current base profile bounds
leases to 60 s and native command duration to 30,000 ticks. Configuration permits
seven registered robots and at most 64 exact skill bindings; C3 cannot execute.
A native named-zone target must match bound target XY/yaw. Only navigate/park
are exposed by this protocol slice.

Only OPERATOR initializes, grants, revokes or shuts down. DRIVER executes an
installed command, reads public observations, cancels or reconciles. Only
PRESENTATION reads full native body poses. These keys authorize gateway roles;
they do not replace canonical owner policy, Decision or source admission.
Initialize fixes the whole run/configuration. Generation, policy and fence
advancement are unsupported; the coordinator must propagate explicit Revoke
before pending or active authority is withdrawn. This is not full A25 evidence.

The private SQLite journal stores configuration, exact grants/acceptance and
append-only reports. It is an adapter journal, not a Python mission/task DB.
DELETE journaling with `synchronous=EXTRA` and `fullfsync=ON` commits acceptance
before native submit and commits revocation before cancel/control. Pending
unexpired grants hold resource slots; accepted commands hold them until a
hash-available terminal cut, while UNKNOWN retains them. A changed payload
under a retained request/execution identity is a typed idempotency conflict.

Execute retries and Reconcile return retained histories ordered by original
`report_cursor`, including actual STARTED and terminal records. Up to 32 original
execution IDs and 512 retained reports fit one bounded response; overflow fails
without silent truncation. The owner must admit retained STARTED and select the
latest cursor per execution for current status. A missing STARTED is never
invented. Reconcile never creates a new ID or rebases a deadline. Cancel, Revoke,
lease expiry and shutdown use the original controller ID and report STOPPED only
after measured low speed and the frozen settle window. Shutdown ACK alone does
not prove stopped motion.

## Public evidence and private native cut

Observe returns own ideal simulated odometry and three physically cast local
proximity rays, with current run/epoch/tick and optional original execution ID.
Odometry pose is SI meters/Z-up/xyzw. The descriptive sensor profile is
`engram.swarm.ideal-own-odometry-rays-contact.v1`; `source_profile_sha256` is the
actual frozen WorldProfile digest, not a hash of that descriptive name. The
registered RobotManifest/source owner must authorize exact sensor names.
No arbitrary body contact identities, evaluator arrays or presentation poses
are emitted as worker observations. The separate presentation role reads 21
native base/wheel body poses. Contact control remains internal in this slice.

Public preimages are deterministic RobotObservation protobuf with
`evidence_sha256` cleared, stored at `artifact_root/evidence/<sha256hex>.pb`,
maximum 1 MiB each and 128 MiB total in this host. Native terminal cuts are stored at
`artifact_root/checkpoints/<sha256hex>.bin`, maximum 64 MiB each and 512MiB total.
Temporary files are exclusive mode 0600; publication is atomic without
replacement; files and parent directories are fsynced before their digest is
returned. Existing CAS objects are read without following symlinks and checked
against their hash. Storage quota exhaustion fails closed.

`World.checkpoint_state()` reads the actual `mjSTATE_INTEGRATION` vector and
saves the complete current MjModel as MJB, including mutable model parameters.
It exports complete controller fields, active original commands, tick, profile,
compiled MJCF, scene/model identities and explicit absence of plugins, external
callbacks and stochastic sensors in this base profile. It never imports state,
sets qpos, drives a controller or performs runtime restore.

Cut format is `EGSWCUT1`, then three unsigned big-endian 64-bit lengths, followed
by canonical finite-number JSON, MJB bytes and little-endian float64 integration
state. The manifest binds each binary section's SHA256, state specification and
count, exact Python/MuJoCo/NumPy/platform and implementation source identities,
full profile and configuration, every pending/accepted original command and
grant, latest reports, previous cursor and prospective terminal report preimage
with its checkpoint hash empty. The terminal report and cut use the same owner
thread tick. The reserved report cursor is committed only after cut publication.

Native/export/write/fsync failure prevents a terminal effect report: latest
status becomes UNKNOWN with no effect hash, new dispatch is denied, and other
active controllers are asked to stop. Reconciliation rechecks retained cut
availability/hash; loss appends UNKNOWN while preserving the original history.
Operational success still requires the independent canonical verifier and
public observations; neither a cut nor adapter COMPLETED grants success.

On actual process restart, unfinished original executions become UNKNOWN and
Initialize refuses the old configured run. Valid retained terminal histories
can be read, but no native world is silently reinitialized beneath them. The
offline independent MJB reload/state-step test qualifies this export only.
Coordinated DB watermark, full restore, new generations, repair and checkpoint
HTTP methods remain later work.

## Declared test world and provenance

`tests/swarm/gateway/static-scene.xml` is an original two-box test recipe allowed
by the frozen World loader. It contains the qualified floor and visible barrier.
All seven base profiles and their controllers are unchanged. This is separate
from the authored-worksite ScenePackage required by final G1 integration.

| Input | SHA256 |
|---|---|
| Static transport test XML | `cf74363f5fde819df6e0a9d3a5a5afad1eb701b345a02231490424b3eef34f89` |
| Compiled transport test MJCF | `b894a2a0c27683aa1d3901853e2a1ce75a38b5a16f2737ca49d9a05eb963f5f9` |
| Frozen WorldProfile | `652557cecd867388de21a7b643735a9b4299c20373e9b873630c3af5690a3973` |

The runtime used this worktree's pinned environment: Python 3.12.13,
MuJoCo 3.13.0, NumPy 2.5.3 and SQLite 3.53.1 on macOS. No dependencies, locks,
third-party assets or model credentials were added. Existing package/license
provenance remains in the coordinator's native pin checkpoint.

## Evidence and review

`tests/swarm/gateway/receipts` retains commands, environment overrides, elapsed
wall time, stdout, stderr and exit codes. Receipts 01–06 cover missing transport,
Hello, Initialize and actual two-command motion; 07–09 cover Revoke; 10–11 cover
malformed/role/scope/fence/deadline/reconcile failures; 12–13 cover actual SIGKILL
and shutdown; 14–17 cover missing native export and missing terminal cut hash,
then independent state-step and durable terminal history; 18–19 cover real
storage faults and CAS fsync fault injection; 20 is the existing native physics
regression. Receipts 08 and 10 retain failed qualification assertions and their
corrections: sub-millimeter passive settling is not forbidden control, and the
wrong-resource test must remain structurally sorted to test scope rejection.
Receipt 21 adds a review-found terminal resource release regression.
Receipt 22 proves the correction. Receipts 24–25 prove that even an invalid-state
checkpoint read cannot mutate controls or latch a fault. Receipt 26 freezes the
source hashes used by the final candidate.

Final focused results (all exit 0):

| Command / receipt | Observed result |
|---|---|
| `PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python:gen/python .venv/bin/python -m unittest discover -s tests/swarm/gateway -v`; receipt 25 | 17 tests passed in 22.430 s: 14 subprocess tests, 2 offline native tests and 1 CAS system-call test |
| Same environment, `-m unittest discover -s tests/swarm/physics -v`; receipt 20 | All 15 existing native physics tests passed in 5.369 s |
| Scoped Ruff check and format check; receipts 23/27 | All checks passed; 6 Python files formatted |
| `git diff --cached --check`; receipt 27 | Passed |

The independent MJB reload plus full integration-state copy matched one further
native integration step within absolute tolerance 1e-12 at a tick between
controller updates. This does not replay Python controllers or qualify restore.

Actual process tests run the native interpreter, Unix socket, journal and
MuJoCo; there is no mocked World or substitute physics. Storage-directory and
missing-file failures run against real subprocess paths. File/directory fsync
exceptions are injected only at the CAS system-call seam in a separately named
unit test. Native offline state restore is test-only. Source admission, a real
model call, canonical success, final authored-scene integration, Linux peer UID,
wrong-UID kernel rejection, power interruption and whole-stack recovery are not
qualified by these tests.

Standards self-review covers only the assigned diff from the fixed base above:
private role and artifact boundaries, generated-code discipline, bounds,
provenance and focused tests. The reviewer is the implementing agent because
this lane is explicitly forbidden to spawn reviewers. Parent-owned independent
Standards/Spec review, task report/ledger and root `just fmt`, `just lint`,
`just test` remain required at integration. Spec self-review checks source
INTERFACES lines 66–78 and 89–92, SW-09's three acceptance points, and the explicitly
accepted export-only exception to whole-stack restore at lines 82–87. No broader
acceptance case is marked DONE here.

Standards findings: the local review found and corrected a read-only export
calling a mutating fault checker. The negative native test retained the failure
and passed after removal. No unresolved implementation violation was identified
within this bounded diff. Root gates and independent review remain unperformed
here, as explicitly delegated to the coordinator.

Spec findings: the local review found and corrected completed grants reserving
resources until their original deadline. The real-process regression now proves
the pending grant is busy and the durably completed grant releases its local
slot. The source requirement to support multiple original executions is at
INTERFACES line 71; no new authority is minted by releasing a gateway slot.
Checkpoint/Restore transport methods (line 69), canonical owner effects (line 77),
full sensor families (line 90), dynamic generations and whole-stack recovery
(line 87) remain partial or coordinator-owned; none is claimed complete here.

Primary references: source-v1/INTERFACES.md sections 4/6/7/8/9, source-v1/TASKS.jsonl
SW-09/SW-10/SW-30, and FR-AUT-003's commit-time authority requirement. The macOS
SDK `sys/un.h` and `sys/ucred.h` define the tested 76-byte xucred peer record.
[Python monotonic clock](https://docs.python.org/3.12/library/time.html#time.monotonic_ns),
[HMAC](https://docs.python.org/3.12/library/hmac.html) and
[Unix streams](https://docs.python.org/3.12/library/asyncio-stream.html) support the
transport boundaries. [MuJoCo state definitions](https://mujoco.readthedocs.io/en/stable/APIreference/APItypes.html#mjtstate)
and the installed 3.13.0 native API define the export.
[SQLite synchronous](https://www.sqlite.org/pragma.html#pragma_synchronous) explains
EXTRA's rollback-journal directory synchronization;
[fullfsync](https://www.sqlite.org/pragma.html#pragma_fullfsync) describes the
macOS-specific flush request. No physical power-loss test was performed.

## Report-production clocks — draft28 follow-up

This bounded follow-up starts at `5260a3c9`, the local cherry-pick of coordinator
draft28 `927a4e8f`. Descriptor `0028-swarm-report-clock.binpb` has SHA-256
`e9159b04002dab4567d19ce5bddee7659d2c08e9ce20a49d197acd9226a4f88e`.
Only the gateway producer, focused tests, this qualification and the ledger
change; the coordinator generated the additive wire fields separately.

`NativeOwner.publish` observes `time.time_ns()` and the authenticated Hello
boot-relative monotonic clock once, before constructing the durable report and
terminal cut. `produced_at` is uncalibrated host UTC at report production;
it is neither exact actuation UTC nor a conversion from simulation ticks.
No calibration bound or synthetic/clamped timestamp is introduced. The cut
preimage and retained report carry these same observations. Reconcile and exact
Execute retries return original bytes, including original STARTED observations.
Older reports are never backfilled with invented production times.

Every newly produced report identifies its actual producer boot. Following an
actual host death, the added UNKNOWN report has the new boot and its monotonic
epoch; prior reports remain byte-identical under their old boot. Monotonic
values are comparable only within one boot. The initial canonical owner profile
must reject a boot mismatch, missing clock fields or reversed clock observations
while retaining existing facts and reservations. No old effect is replayed,
no new world is initialized, and no whole-stack recovery is claimed.

Receipts 28–29 retain the native missing-clock RED and GREEN; 30–31 retain the
actual SIGKILL/restart boot-lineage RED and GREEN. Receipt 32 passes all 17 gateway
tests in 22.494 seconds, including positive strictly ordered monotonic observations
across two overlapping execution IDs, same-host UTC before/after bounds,
exact history retries and matching clock fields in the terminal cut preimage.
Those local before/after checks are test observations, not clock calibration.
Receipts 33–34 pass scoped Ruff lint and formatting. No source changes occurred
during those full focused checks.

Local Standards/Spec review of the follow-up against `5260a3c9` found no further
defect in the assigned producer seam. This implementing-agent review does not
replace the parent's independent review. Canonical admission/reversal and Outcome
lineage tests belong to the owner lane. Root fmt/lint/test, G1 and LIVE acceptance
remain coordinator-owned and unclaimed here; no controller/profile/recipe changed.

The [independent Standards review at `2d259356`](reviews/2d259356-standards.md)
found no runtime defect and one P3 documentation error: Initialize does not carry
a Decision reference. The authority description above now states the gateway's
structural/configuration checks and the trusted owner's canonical admission
responsibility. This documentation correction changes no runtime behavior;
only the scoped diff and retained review were checked, with no tests rerun.
