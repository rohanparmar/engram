# Scoped public mission reads

Status: **bounded owner implementation; synthetic qualification only**. This
implements the Rust owner side of [draft 30](context-contract.md). Actual HTTP
serialization, model tools, operative policy approval and campaign acceptance
remain separate. Root gates and independent fixed-commit review are assigned
to the coordinator; no full SW-07/SW-09/SW-10/SW-11 completion is claimed.

The concrete public methods are `MissionStore::read_context(&mut self, actor,
query) -> Result<MissionContext, MissionError>` and
`MissionStore::read_result(&mut self, actor, query) -> Result<MissionResult,
MissionError>`. Both use trusted authenticated sessions, the current source
candidate, one scoped repeatable-read transaction and the existing mission row
lock. They append no Events and create no new authority or persistence store.
Existing privileged `MissionStore::read` behavior is unchanged.

The supervisor must be the current mission supervisor at the current generation.
A worker must match the frozen actor/robot binding and current registered, pinned
manifest at that generation. Worker context includes only currently assigned
tasks and that robot's frozen public SkillRequest. Public revisions let a caller
form `task.<name>` and `robot.<uuid>` expected revisions; resource booleans describe
reservations only. Fences, grants, policy bytes, Procedure internals, controller
targets, gateway authority, private world state and native cuts are excluded.

Original-key lookup is scoped to the authenticated requester. It returns the
exact retained receipt; an original worker also receives its exact original
intent, including old expected revisions. Execution-ID lookup is mission-scoped
for the supervisor and original-actor/robot-scoped for the worker. After VERIFIED
clears assignment, the task disappears from worker context while original
request recovery remains available under current authorization. A renewed
generation can recover that historical result; an old generation cannot.
`found=false` means only an authorized own-key lookup had no retained result at
that snapshot. It is not evidence of no physical effect. An uncertain caller
must preserve the original key and bytes for any retry.

History uses admitted owner Events in mission-local sequence order. Summary
delivery comes from the current outbox in the same transaction; a dispatch can
change it without changing the admitted history cursor. The latest task execution
excludes denied attempts. Canonical Outcome status, public observation IDs and
original report-production observation bounds remain distinct from local adapter
completion. Earlier UNKNOWN Outcomes remain in history after a separately keyed
successful verification; a read never promotes UNKNOWN or releases resources.

Context pages contain at most 32 tasks and result pages at most 64 history
entries; defaults are 16. Byte limits are 4096..65536, default 32768, and callers
may request 8192. The owner bounds the complete canonical protobuf encoding,
including header, retained receipt, summary and continuation fields. Whole-item
pagination preserves the last returned cursor. If required content or the first
item cannot fit, `ResponseBudgetExceeded` refuses the response. An invalid range
returns `InvalidArgument`. The HTTP adapter must also bound its complete actual
JSON bytes by the same requested/default limit and its hard cap; these are byte
bounds, not a token-count guarantee.

## Observed checks

All 21 actual PostgreSQL/native owner tests pass in 8.34 seconds. The new cases
exercise current actor/role/generation/scope, assignment-limited task pages,
manifest-change refusal even for absent keys, exact-size and one-byte-under
context bounds, long history pagination by count and bytes, retained denial and
original execution recovery, current delivery with unchanged cursor, projection
rebuild, and byte-identical reads in independent OS processes. The native
public-observation and durable-cut test additionally checks successful Outcome
projection and original worker recovery after assignment release.

Seventeen pure Decision/mission checks and the payload-admission test pass.
Scoped Rust formatting and Hub all-target Clippy pass with warnings denied.
Original missing-method reds, an exact-page continuation-size regression,
compile/query development failures, the existing replaced-supervisor error
expectation correction and Clippy corrections are retained. No immutable row,
source policy, migration, fixture allowlist, ownership API or shared contract was
changed to obtain those results. Migrations 0047, 0048 and 0049 remain exact.

The final database command is the existing owned
`tests/swarm/execution_owner/run.py` without test-name filtering. It uses the
managed cache, cached database image and offline variables documented in
[execution qualification](execution-qualification.md), with evidence directory
`.cache/swarm-evidence/execution-owner/context-final-db`. Every started database
run recorded its owned-container check and cleanup. The ordinary payload command
reports the 21 explicitly ignored database cases; those same cases executed in
the dedicated owned-database command above.

Exact commands, terminal exits, output hashes, synthetic cold-process artifacts,
environment declarations and source hashes are retained in
`tests/swarm/execution_owner/evidence/context-review.json.gz` and
`tests/swarm/execution_owner/evidence/context-review.manifest.json`. No native
cut, sensor payload, private credential or operative bundle is published. Fixed
synthetic database login values remain in the recorded setup arguments.

## Service future integration correction

Actual Axum route compilation exposed a `Send` bound absent from the standalone
owner tests. A new `tokio::spawn` regression calling both public read methods
reproduced the same `FnOnce` lifetime error. The task filter is now fully
collected before awaiting history queries, so its borrowed closure does not
remain inside the service future. This copies at most 128 pairs of references,
the existing mission task bound, and changes no authorization or page semantics.
The four context cases pass through actual PostgreSQL, including the spawned
service task and independent-process recovery; scoped formatting and Hub
all-target Clippy pass. Exact red/green source snapshots, command receipts and
final source hashes are retained in
`tests/swarm/execution_owner/evidence/context-send-review.json.gz` and its
manifest. The HTTP lane owns the independent Axum rerun; root gates and broader
acceptance remain separate.
