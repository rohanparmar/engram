# G1 mission bootstrap qualification — partial

This is the explicitly assigned production provisioning slice of SW-09/SW-13,
based on `c20eca0b0ded40c352d2e6261a201eee3f7dd50d`. It supplies a concrete
candidate and the existing PostgreSQL mission owner. It does not complete G1
or any canonical task-graph milestone.

## Production boundary

`services/inspector-api/src/swarm/bootstrap.rs` accepts retained, trusted
launcher input through `G1BootstrapInput`. The input uses the existing
`GatewayInitialize`, worker/skill/verification messages, a supplied
`ValidatedRobotManifest` for each of the seven named robots, artifact
provenance, goal/design preimages, UUIDv7 identities, private signing keys and
an explicit UTC key-validity interval. The launcher must retain those exact
inputs across restart. The builder generates no IDs, keys, manifest fields or
signatures. It imports no test fixture or previous demonstration profile.

`G1BootstrapCandidate::build(&input)` is pure. It checks exact C1/robot/sensor
bindings, the declared available Procedure/adapter capability, canonical
Procedure and binding digests, initial generation/fences, bounded motion and
the complete roster. It computes the goal/design hashes and returns the exact
execution profile, native initialization message, append-once source candidate
and strict Cedar candidate. The existing owner validators and exact Cedar
schema are exposed through three read-only Hub exports; their semantics are
unchanged. The actual pinned `cedar-policy/4.12.0` compiler validates the
candidate against the existing strict request schema.

The Cedar candidate permits only the supplied worker/C1 action, one initial
assignment and its exact mission/run/boot, Procedure, manifest, profile,
authority, resources/fences and motion bounds. It requires SIMULATED evidence
and clear safety state. It contains no wildcard, model-supplied authority or
second-assignment permission. Dynamic native clock/tick checks and the current
policy/authority evaluation remain the existing execution owner's obligation.

The manifest artifact SHA is the existing local known-field storage digest.
It does not establish the opaque declared hash or an undefined canonical
signature preimage. Registry integrity remains `false`. Imported scene,
physics, model, recipe and verifier identities are supplied by the launcher;
the native gateway still owes their actual artifact/world validation. A static
recipe identity is not relabeled as a digest of the MJCF string.

## Provisioning and restart

`candidate.provision(&mut setup_client, app_database_url, registry)` returns
`ProvisionedMission`: the authoritative `MissionStore`, seven exact registration
receipts, the creation receipt and execution-profile receipt. The caller owns
the local PostgreSQL configuration and existing canonical schema. The helper
creates only the dedicated tenant/site/actor rows, refuses conflicting existing
rows and source-policy bytes, then uses existing source admission, mission and
robot-registry transactions. It creates no second state or authority store.

The complete public candidate is bound through the existing immutable creation
operation's idempotency key. `candidate_sha256()` documents its domain-separated,
length-delimited preimage over existing canonical public messages, source
candidate, supplied manifest storage/provenance and goal/design/actor identities.
Private signing keys are excluded. This is a local bootstrap identity, not a
protocol signature. Changed model/static/MJCF or other candidate bytes produce
a different key, which the existing mission owner refuses once that mission
has been created.

Creation must be admitted before initial manifest activation. The additive
`RobotRegistry::register_initial_manifest` checks generation, version and exact
storage digest under the existing robot lock before insertion. It permits only
generation-one creation or exact replay. The original `register_manifest`
continues to support its existing intentional version-activation behavior.

The existing owners commit separately. A later failure can leave earlier exact
setup receipts durable; retry the same retained candidate to finish. This is
not a global setup transaction. A fresh process can reopen the existing owner
and rebuild the same mission from admitted history. No assignment, dispatch,
grant, Decision, Outcome or Cedar activation is performed by provisioning.
An already provisioned mission may separately acquire approved policy history;
reopening it does not reset that history.

## Approval and acceptance limits

Product Spec's human-review gate requires approval before changing a Cedar
policy bundle. The candidate bytes are prepared for that review. This helper
never calls `configure_execution_policy`, accepts no approval boolean and
does not interpret local source admission as operative policy approval. The
coordinator owns the exact operative bundle/run approval and launcher wiring.

Qualification uses explicitly synthetic declarations and private OS-random
fixture signing material through the real production constructor and actual
PostgreSQL owners. It proves provisioning behavior, not a LIVE model,
authored-world motion, GPU viewer, successful physical effect or full G1. No
model time was consumed. Root `just fmt`, `just lint`, `just test` and independent
review belong to the coordinator's integrated checkpoint and remain unclaimed
by this isolated slice.

## Retained checks

`tests/swarm/bootstrap/run.py` reuses the reviewed mission harness, applies
canonical migrations to a fresh owned container and cleans up by inspected
immutable container identity. It uses the pinned managed tool cache with an
isolated Cargo target and all normal offline switches. No setup download or
dependency/lock/schema/protocol change was needed.

The evidence packet under `tests/swarm/bootstrap/evidence/` retains commands,
terminal exits, stdout/stderr hashes, source copies, database-image identity and
all failed attempts. Development records include the missing-module and
missing-method compiler reds, the actual changed-native-candidate retry red,
the actual pre-admission manifest-activation red, one test's unsupported Debug
assertion correction, and scoped Clippy documentation/length corrections.
Private runtime input files are excluded and the cold-process fixture removes
its own private signer file after the child terminates.

The fixed-source run passed nine cases in 1.03 seconds (7.499 seconds including
the Cargo command), plus its independently launched cold-read child. Inspector
Clippy passed in 5.080 seconds and Hub library Clippy in 21.227 seconds; scoped
Rust/Python formatting, Ruff and whitespace checks passed. The qualification covers pure candidate validation, exact retained
inputs, sensor/Procedure/lease/key-bound refusal, independent concurrent initial
registration, exact setup replay, no initial policy/assignment/execution,
source-policy conflict, expired write-free setup, changed native configuration,
failed admission before activation and a real cold-process read/rebuild.
Exact final check durations and packet hashes are recorded in the packet's
evidence manifest; no broader acceptance follows from those checks.

## Cold-read fixture lifecycle correction

Independent Standards review identified that the original cold-read fixture
waited without a deadline and removed its private input only after a successful
child wait. Owner regressions reproduced both failures at that actual fixture
seam: a missing executable left the input behind, and a one-second child ignored
the requested 100 ms deadline. The red regressions removed their exact leftovers.

The test-only helper now owns its newly created directory before any private
write, owns the child before waiting, and kills/reaps that child on timeout or
error before removing its exact input and directory. The ordinary cold database
read has a ten-second deadline. No production bootstrap behavior changed.

The two actual-process regressions passed; the blocked-child case returned in
123 ms and confirmed the child no longer existed. The final owned PostgreSQL
run passed all eleven cases in 0.89 seconds, including the original separate
cold read/rebuild process. Private signer files remain excluded from evidence.
Commands, both red failures, source snapshots, final checks and hashes are in
`tests/swarm/bootstrap/evidence/bootstrap-child-review.manifest.json` and its
adjacent archive. Root gates and operative approval remain coordinator-owned.
