Canonical named lift qualification — 2026-09-17

Bounded SW-09/SW-10 slice on task/SW-10-canonical-lift, base 4bfaedb2 plus
contract 8d2aacdc (local equivalent f3eeb59e). Source: source-v1/TASKS.jsonl,
INTERFACES.md and SIMULATION_AND_SERVICE.md sections 2–4. Coordinator owns
combined review, root gates, ledger and task acceptance; this is not task DONE.

The existing owner now accepts lift only through explicitly selected execution
profile v2 and Cedar context mapping v2. Trusted profile qualification fixes the
native C1/C2 lift axis, named load=0 m or travel=0.25 m detent, joint sensor and
mechanism profile hash. It bounds speed to 0.15 m/s, position tolerance to 0.005 m,
stopped speed to 0.02 m/s and effort to 600 N. The native gateway checks these
against its installed axis, detent and profile before accepting configuration.
No model pose setter, teleport, new operative policy or bootstrap activation exists.
Current manifest and available joint sensor admission remain owner requirements.

ActionProposal, Decision, reservation and outbox use the existing atomic owner
transaction. Lift proposal parameters are target_name, joint_name and
target_position_m; its expected effect and successful predicate are
simulation.lift-at-detent-stopped, not a navigation effect. The production driver
uses the existing authenticated Unix socket. A lost Execute acknowledgement is
reconciled under the original execution ID; collector reopen preserves first
sample identity and rechecks current admission before canonical delivery.

NativeOdometryCollector::open_joints is a separately selected collector mode with
its own journal digest domain and explicit v2 observation schema registration.
Joint observations require bounded, equally sized finite arrays. Verification
requires the exact qualified single joint, matching sensor/profile, named height,
stopped speed, bounded effort and the existing complete fresh stopped interval.
Missing, incomplete, wrong-joint and stale evidence remains UNKNOWN and retains
reservations. Completed adapter reports alone cannot produce a Verified Outcome.

Compatibility: execution_schema_registrations retains descriptor29 and the old
validator manifest hashes. lift_execution_schema_registrations adds descriptor35
and a separate lift manifest for execution/observation v2. Old registration rejects
v2 and disguised joint payloads; profile v1 rejects any lift qualification, even on
a navigation binding. Existing Cedar schema/mapping v1 bytes are unchanged. Generic
adapter-report and UNKNOWN history still use v1 because their payload contracts
and authority are unchanged; v2 profile, policy, lift request and successful lift
verification use v2. Replay checks the successful predicate and effect against the
original skill. Legacy unqualified native lift tracing remains a separate native
fixture capability and cannot enter the canonical v1 lift path.

Evidence: evidence/lift-native-20260917.tar.gz and its adjacent manifest. It includes
source preimages and SHA256 map, exact retained commands/logs, canonical signed
Events and final verification/profile/policy protobufs. Private Unix credentials,
private runtime journals and database contents are excluded. Initial public schema
RED proves joint data was refused. Subsequent failures identify missing resource
scope, canonical schema ordering and journal registration, then successful native
qualification. Timing-gap UNKNOWN was retained and test polling cadence corrected
without relaxing freshness. A combined compatibility invocation collided on the
shared native/ evidence directory; separate qualification directories avoid this.
The legacy bridge also needed the repository root on both Python import paths for
the existing native_material tools import. These failures are disclosed in logs.

Observed narrow checks:
- Three public profile/schema/Cedar mapping tests PASS (0.02 s).
- Actual native lift + owned PostgreSQL + production collector PASS twice,
  final 11.48 s with 41 observations and canonical Verified Outcome. Includes
  real lost acknowledgement, original-ID reconciliation, collector reopen,
  UNKNOWN negative evidence, successful resource release and replay equality.
  Wrong-joint negative observations are explicitly corrupted signed fixtures;
  successful lift observations are actual native originals.
- Two native Python transport/qualification tests PASS (7.670 s), including old
  unqualified tracing and rejection of mismatched native qualification.
- Three legacy execution-owner cases PASS (4.54 s), including actual native park
  completion and canonical public interval plus Cedar decision behavior.
- Six legacy odometry collector tests PASS (23.74 s), including actual native
  database-failure/reopen delivery and an explicitly recorded replay fixture.
- Changed Rust formatting and git diff --check PASS.
- Targeted Rust Clippy with -D warnings and changed Python Ruff checks PASS.

Exact managed entry points: cargo test --offline --locked -p engram-hub --test
swarm_lift; python tests/swarm/lift/run.py; python tests/swarm/odometry/run.py;
Python unittest tests.swarm.lift.test_gateway_qualification and
tests.swarm.gateway.test_mechanism_transport. Use the repository managed tool
cache, an owned MuJoCo virtual environment and isolated CARGO_TARGET_DIR.

Limitations: this qualifies one C1 travel detent on the pinned current mechanism
geometry, not every carrier/load/detent or physical hardware. No gantry, attachment,
cooperative action, charging, supervisor/model tool or launcher integration is
claimed. Existing G1 bootstrap remains drive-only. No HTTP browser or LIVE/model
run was performed. Full just fmt/lint/test and independent fixed-commit reviews
are deferred to coordinator integration; narrow checks are not whole-repo gates.
