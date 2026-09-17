# Trusted mission tools: bounded transport qualification

This SW-11 slice connects the existing `CodexDriver` tool seam to generated
mission HTTP contracts. It proves synthetic TCP transport and the installed
Codex tool boundary. It does not prove a canonical owner Outcome, LIVE model
behavior, G1, fleet coordination, or an operative policy activation. The source
SW-11/SW-13 acceptance remains open. The coordinator owns integration, independent
reviews, the engineering ledger entry, and full root gates.

The assigned base is `264acec8ae3874dcbc4836168fad4cd9d7343fa5`. Runtime changes
are the new `python/engram_swarm/agents/mission_tools.py` and the explicitly
authorized `retry_operation` allowlist entry in `codex.py`. There are no new
dependencies or changes to generated bindings, mission ownership, the HTTP
server, physics, or model launch behavior. The user's accepted Codex driver
replaces the source plan's separate API-key driver; this slice performs no
provider inference or authentication mutation.

Source contracts are `source-v1/TASKS.jsonl` SW-11/SW-13,
`source-v1/ASTRA_AND_CAD.md` sections 1–3/5–6, `source-v1/INTERFACES.md`
sections 1/5/8/9, and canonical `proto/engram/demo/v1/swarm.proto`. HTTP encoding,
route, framing and denial semantics were coordinated with the HTTP owner and
checked against fixed `c92cf6e46440ae894684dc3e16783090076d57c5`. That server's
actual PostgreSQL qualification is separate evidence, not executed by these
tests.

## Trusted launcher seam

Create an owned, canonical absolute directory with mode 0700 before constructing
the adapter. Supply real registered scope and identity from trusted launcher
state, never model arguments. The example describes integration; it does not
create credentials or authorize a run.

```python
from engram_swarm.agents.mission_tools import MissionTools

mission_tools = MissionTools(
    origin=private_loopback_origin,  # exactly http://127.0.0.1:<port>
    bearer_token=private_token,     # 64 lowercase hexadecimal characters
    scope=registered_scope,         # generated engram.demo.v1.Scope
    role="worker",                 # or "supervisor"
    robot_id=registered_robot_uuid_bytes,
    actor_id=registered_actor_uuid_bytes,
    coordinator_generation=current_generation,
    operation_directory=private_owned_directory,
    timeout_seconds=2,
)
# The separately authorized launcher selects the existing live/fixture driver.
result = await driver.run(goal=immutable_goal, role="worker-c1", tools=mission_tools.tools())
```

Each adapter binds one role/actor/generation/robot. The model receives four
closed tools: `get_worker_context` (supervisor: `get_mission_context`),
`request_skill` (supervisor: `request_assignment`), `get_execution`, and
`retry_operation`. Skill names/argument names derive from the generated
`SkillRequest` descriptor. Models supply public task/robot revisions and
proposals; the runner injects mission/robot identity and constructs canonical
`WorkerIntent` expected revisions. The supervisor adapter targets its trusted
robot binding; broader fleet selection is outside this slice.

Context arguments are `afterTaskName`, decimal-string `expectedMissionSequence`,
and `maxTasks` (1–32). A skill proposal supplies `taskName`, decimal-string
`taskRevision`/`robotRevision`, and `request`, for example
`{"navigate":{"destinationZone":"work-c1"}}`. Assignment omits `request`.
`get_execution` takes `selector` containing exactly `idempotencyKey` or
`executionId`, decimal-string `afterMissionSequence`, and `maxItems` (1–16).
Execution IDs are canonical padded standard base64 UUIDv7 bytes; operation keys
are canonical UUIDv7 strings. `retry_operation` takes only `idempotencyKey`.

## Recovery and trust boundary

Before the first POST, the host exclusively creates and fsyncs an immutable
mode-0600 receipt plus its directory. The receipt binds exact model call
identity, argument digest, generated original key, exact request bytes and SHA,
scope, role, actor, robot, and coordinator generation. The journal rejects
symlinks, non-owned/non-private/nonregular/hard-linked files, malformed data,
scope changes and exhaustion (128 records, 32 KiB each). Token rotation under
the same identity can recover; a new actor/generation cannot reuse old records.
Records are retry bookkeeping and have no authority or cached mission state.

A repeated call or repeated identical proposal retains its original key.
Changed arguments under one call identity conflict before HTTP. On timeout,
connection loss, denial, or output overflow after POST, the original non-secret
`operationKey` remains available. `get_execution` is always read-only.
`retry_operation` first reads the original key; a found result is returned,
while an authorized absent-at-read result permits only the exact saved POST.
There is no background retry, new key, revision rewrite or physical-effect
inference. The canonical owner's transactional idempotency remains necessary
when an earlier POST is still in flight.

Fresh context includes at most 16 own journal keys and a truncation flag.
“Unreconciled” means not freshly read from the owner in this context; these
immutable records can include completed/denied operations and do not assert
that work remains pending. No journal path, credential, old model transcript,
policy grant, simulator state or presentation data enters model tools.

Generated protobuf JSON is the serialization source. The client requires
scalar defaults, canonical names/u64 strings/base64, known enum values, unique
fields, matching scope and current worker binding. HTTP is numeric IPv4
loopback only with private Authorization, exact Host/Origin, fixed
Content-Length and application/json. It has a total configured deadline
(default 2 seconds, maximum 5), 8 KiB headers, 7 KiB HTTP bodies, and a final
8 KiB tool-result cap. It refuses redirects, chunked/compressed responses and
ambiguous framing. A body cap failure does not imply that a POST had no effect.

HTTP 202 returns the unchanged generated `IntentReceipt`: it can record a
denial with Decision ID, `error`, and empty execution ID. It does not grant
executability or verified success. Non-2xx generated errors retain stable code,
retryability and UUIDv7 correlation in `errorDetail`; remote reason text is
cleared. Local failures use stable diagnostics. Missing, pending and UNKNOWN
results never become success in this adapter.

## Observed checks and retained evidence

On macOS arm64, own Python 3.12.13 environment, protobuf 7.36.1, jsonschema
4.26.0 and Ruff 0.16.6:

- Final 16 TCP/tool tests: PASS, 3.445826 seconds including process startup;
  unittest reports 3.311 seconds (`39-packet-transport`).
- Four existing driver regressions: PASS, 8.178618 seconds
  (`24-driver-regression`): authority fields, exact original calls, nested
  closed schemas, and remote/recursive schema reference refusal. `codex.py`
  has identical bytes in that run and the final transport run.
- Final scoped Ruff lint and format check: PASS (`40`/`41`). No broad root
  fmt/lint/test, real mission HTTP/PostgreSQL composition, LIVE calls, or policy
  activation ran in this slice; those remain coordinator work.

The tests use actual TCP connections and an actual pinned Codex 0.154.0
app-server process with a local forced provider fixture. The retained result
is `LOCAL_FORCED_TOOL_FIXTURE_NOT_LIVE`, with zero children left alive. Native
binary SHA is `4f85982624b3898c8991cb80c0981b2aa71070e3537046c9a95950318a95afcc`.
The fixture never invokes an inference provider. Tests include actual lost
responses and deadlines, 429 metadata sanitization, retained 202 denial,
scope/enum/malformed/size rejection, fsync failure before POST, token rotation,
exact restart recovery, concurrent duplicate proposals, altered request
preimages, unsafe files, journal exhaustion and read-only result behavior.

[The evidence manifest](evidence/mission-tools-20260917.manifest.json) identifies
[the compressed packet](evidence/mission-tools-20260917.tar.gz), every retained
file SHA, command/exit/output/elapsed receipt and source preimage. It includes
all 42 development receipts, including behavioral reds, two test-edit syntax
failures and the initial unused-import lint failure. None were discarded or
counted as acceptance. Final TCP transcripts retain original public request
and fixture-response bytes with Authorization headers omitted; deliberately
hostile bodies contain only the public synthetic test token. The final Codex
fixture receipt and delivered fixture requests are also retained. No operative
credential or private runtime CAS is included.

## Journal replacement review correction

The Standards review of `082569d515af6c04cecb19d4ff87e511385bccf9` found a
boundedness defect: POST revalidation closed its validated receipt descriptor,
then reopened the pathname for fsync. A FIFO replacing the entry in that gap
could block synchronously before the HTTP timeout.

The correction keeps the nonblocking, validated descriptor open through record
validation and fsync. It compares the current directory entry with that
descriptor before syncing, then returns the validated record for the existing
exact-request equality check. There is no second pathname open in `_post`.
An observed replacement is refused with `INVALID_OPERATION_JOURNAL` and the
original operation key. The journal remains private retry bookkeeping; this
does not change canonical idempotency, authority, recovery keys or HTTP fields.

The new regression replaces the actual owned regular file with a mode-0600 FIFO
after its bounded read. A separate child process keeps the test runner alive
when the old code blocks. Red `43-journal-fifo-red` reached the FIFO, exceeded
the three-second child deadline and failed; the parent killed and reaped that
owned child and cleaned its temporary directory. Green `44-journal-fifo-green`
refused the replacement, retained the original key and sent no TCP request
(0.282823 seconds including child startup). The original synthetic receipt,
child output/exit and empty green TCP transcript are retained.

All 17 tool tests, including the original 16 cases and installed Codex fixture,
pass after formatting: `49-journal-module-full`, 3.586818 seconds including
startup (unittest: 3.455 seconds). Use the module invocation:

```sh
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python:gen/python \
  .venv/bin/python -m unittest tests.swarm.agents.test_mission_tools
```

The earlier direct-script full-suite invocation `46-journal-full` failed one
fixture import because the repository root was absent from its module search
path; all other 16 cases passed. That attempt is retained. No source change was
needed for the corrected invocation. Scoped Ruff lint and format checks pass
(`47`/`48`) on the same final source. `codex.py`, generated contracts and the
original evidence packet retain their exact bytes. No broader driver or root
tests were rerun; this slice makes no LIVE, G1 or canonical owner claim.

[The additive correction manifest](evidence/mission-tools-journal-20260917.manifest.json)
authenticates [the correction packet](evidence/mission-tools-journal-20260917.tar.gz),
all seven attempt receipts, source preimages and the original review. The packet
also binds the unchanged original evidence digest. Independent correction
closure and coordinator integration remain required.
