# Evaluated simulation policy owner

Status: **bounded Cedar correction; fixture qualification only**. Independent
review and combined root/migration/security checks remain coordinator-owned.
No operative policy was activated and no human policy approval, LIVE run, G1
acceptance or full SW-09/SW-10 completion is inferred from these tests.

The original owner review found a hardcoded policy Allow. A real PostgreSQL
regression reproduced an execution being created with a profile but no evaluated
Cedar bundle. The corrected owner requires a separately admitted exact policy
fact. Profile presence alone cannot authorize a request or a retained success.

## Concrete server seam

`MissionStore::configure_execution_policy(actor, mission, bundle, expected_epoch,
key)` takes a trusted authenticated operator session and returns an IntentReceipt.
This is a Rust server operation, absent from WorkerIntent and public model HTTP
input. It requires the current role, actor, scope, coordinator generation, source
policy and active manifests before returning an exact retry. It supplies no
human approval token. The operator must obtain the specification's approval for
an exact nonfixture bundle before activating it; an operator role or fixture
receipt is insufficient. No launcher caller, implicit default or operative
candidate is included here.

One mission row lock serializes policy admission, skill requests and command
release. Migration 0049 adds only an immutable private index of policy epoch,
complete-bundle SHA-256 and admitted Event ID. Complete policy bytes remain in
the canonical Event. Expected epoch advances exactly once; changed bytes under
a retained key conflict. An injected index failure leaves neither the policy
Event, index, operation receipt nor mission-sequence change.

A pending command keeps its original execution ID and bytes after a policy
change, and subsequent dispatch refuses its old bundle SHA/epoch. Once a command
is DISPATCHED, ACKNOWLEDGED or UNKNOWN, policy replacement is refused while its
task is unverified. Response loss counts as a release. Only the existing admitted
public verifier's successful stopped-duration conclusion and original terminal
reconciliation clear that barrier. No remote revoke/ack barrier or new gateway
authority protocol is claimed; the existing gateway grant epoch remains distinct
from this Cedar bundle epoch.

## Evaluation and provenance

The exact supported engine is `cedar-policy/4.12.0`, without extension or
experimental features; setup source/license/lock receipts are recorded in
[cedar-setup.md](cedar-setup.md). The mapping pin is
`engram-simulation-cedar-context-v1`. The fixed schema's canonical JSON SHA-256 is
`b671c5a93418c8761fd5eee9b79b2db01be2460864df4b36515952e833f19bf3`.

The owner applies strict policy validation and schema-validates the actual
Request, Context and Entities. There are no templates, unresolved slots, partial
results or model-supplied policy results. Any Cedar diagnostic error makes the
recorded stage ERROR and denies the command, including raw Allow with an erroring
forbid. This addresses Cedar's documented skip-on-error behavior. Primary API
references: [Authorizer](https://docs.rs/cedar-policy/4.12.0/cedar_policy/struct.Authorizer.html),
[Validator](https://docs.rs/cedar-policy/4.12.0/cedar_policy/struct.Validator.html),
and [Cedar data types](https://docs.cedarpolicy.com/policies/syntax-datatypes.html).

The canonical request has typed Worker principal, navigate/park Action, Robot
resource and empty entities. Context derives only from the locked mission,
immutable execution profile, authenticated original worker and gateway session:
tenant/site/purpose/mission/run; task and zone; profile, binding, Procedure and
manifest identities/digests; active manifest and coordinator generations; grant
identity/epoch; sorted resources and fences; task/robot revisions; original boot,
run epoch, current tick/monotonic observation and safety state; SIMULATED evidence
class and bounded duration/speed. Unsigned 64-bit domain values use decimal
strings to avoid Cedar Long truncation. Duration is a bounded Long; speed uses
its exact finite f64 bits as a string, alongside the owner's numeric bounds.

Bundle identity covers deterministic complete SimulationCedarPolicy bytes.
Every Decision retains exact canonical server-built request JSON and SHA-256,
bundle SHA/epoch, actual result and sorted unique policy reason IDs. Canonical
AuthorizationDecision carries the actual stage and policy artifact; its SQL
index retains name/version/digest. Rebuild reconstructs the historical trusted
request and re-evaluates the exact historical bundle. Dispatch evaluates the
current bundle against current locked facts before releasing the original bytes.
The separate memory-independent simulation stage remains explicit and cannot
override any earlier denial or abstention.

Limits: schema 16 KiB, policy text 64 KiB, canonical request 32 KiB, at most 64
policies and 64 reason IDs of at most 128 UTF-8 bytes each. Payload admission
also validates typed request shape; a digest-consistent JSON null was reproduced
as an invalid accepted receipt before this check and is now refused.

## Observed qualification

All 17 actual PostgreSQL/native owner tests pass on the final source (4.79 s),
including empty deny, explicit forbid, genuine arithmetic diagnostic failure,
exact permit, denial retries, role/actor/generation refusal, atomic rollback,
current-context dispatch and retry refusal, changed-bundle fencing, all released
outbox dispositions, and three independent-process policy-update/dispatch races.
Only one side of each race can succeed. Existing process-loss, source admission,
FIFO refusal, canonical Procedure reuse and real native public-observation/cut
verification continue passing. An actual VERIFIED task permits a later policy
epoch; UNKNOWN retains reservations and the policy-change barrier.

The first fixture candidate used a deeply nested conjunction and returned ERROR
on the largest debug-test futures. The identical test passed in a separately
recorded 8 MiB-stack diagnostic run. Pinned Cedar's evaluator checks remaining
stack before recursive evaluation. The final candidate uses one flat record
equality with all the same exact constraints, following Cedar's record syntax.
The final 17-test qualification uses the default stack; no engine check is
bypassed. Test-generated candidates and requests are archived separately from
any future operative G1 bundle and carry only synthetic identities/data.

Pure Decision/mission checks pass (17 tests); the public report payload test,
scoped Rust formatting and Hub all-target Clippy pass. The initial scoped Clippy
run found a documentation-format issue; its correction and all earlier failures
are retained. Exact commands, output hashes, candidate bytes, source hashes and
environment declarations are in the
[policy evidence](https://github.com/rohanparmar/engram/blob/e956d3342c61f39939b500ff512db9b79b13d6c7/tests/swarm/execution_owner/evidence/cedar-policy-review.json.gz)
and [manifest](https://github.com/rohanparmar/engram/blob/e956d3342c61f39939b500ff512db9b79b13d6c7/tests/swarm/execution_owner/evidence/cedar-policy-review.manifest.json).
The command is the existing owned `tests/swarm/execution_owner/run.py` with the
managed tool cache and offline environment documented in
[execution-qualification.md](execution-qualification.md). All owned database
containers were removed after these runs. Opaque native cuts remain private CAS
artifacts; their hidden state is not decoded to grade success.

Migration 0048 remains byte-exact at
`970cd65003798bf9e0ad139bb4f424f1360b292c90a94f5256b2c6439f577a4a`.
Migration 0049 candidate SHA-256 is
`b8b84c6a8cf02a62baa523128296b755240b82d600a487d1c7a3b6c4c31c08f1`.
The coordinator owns migration manifest/security/schema/version reconciliation
and the combined root gates. Existing physical policies, old ownership APIs,
source transcripts and task statuses are unchanged.

## Typed replay qualification follow-up

Independent Spec review identified a missing negative rebuild qualification in
`e956d334`: positive rebuilds and JSON-null payload refusal did not exercise
well-typed but mismatched policy history. A separate PostgreSQL test now appends
independently signed synthetic facts through actual source admission, then
indexes only those new admitted Events using normal scoped `engram_app`
privileges. It never changes an old Event, source policy or immutability trigger.

Four cases pass in 1.33 seconds: a matching control rebuilds; a changed typed
request with recomputed request/current-state hashes, a forged evaluation result,
and an old bundle receipt following a separately admitted next epoch each fail
with `InvalidStoredState`. Failed rebuilds preserve task/robot/resource values
and row versions, the current mission head, and every immutable admitted Event
byte. The original denied request and each independently signed input are
retained. This is coverage of existing fail-closed behavior, not a new production
fix or a claim that the original tests already proved these cases.

The first focused run passed; scoped Clippy then required `clone_from` in the
test fixture. The correction, final focused run and checks are retained in
[replay evidence](https://github.com/rohanparmar/engram/blob/79637113a258f69ea708f4a2f58125eab55274e0/tests/swarm/execution_owner/evidence/cedar-replay-review.json.gz)
and its [manifest](https://github.com/rohanparmar/engram/blob/79637113a258f69ea708f4a2f58125eab55274e0/tests/swarm/execution_owner/evidence/cedar-replay-review.manifest.json).
No operative activation, policy approval, migration change or combined root
qualification is included. Independent closure review remains separate.
