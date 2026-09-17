# Native named lift transport qualification — 2026-09-17

The private authenticated gateway now runs C1/C2 lift commands through the shared
World when the operator selects the exact installed mechanism profile. The model
proposal carries only the named detent (`load` = 0 m, `travel` = 0.25 m); actuator
values and arbitrary poses/heights remain unavailable. Initialization verifies
native model identity. Exact task, robot and mechanism resources remain required,
with existing boot, lease, generation, fence and accepted-before-dispatch journal
checks. Native cuts include mechanism state and implementation identities.

The actual subprocess/socket/native test passed: C1 reaches 0.25 m within 0.003 m,
public joint velocity is below 0.02 m/s, evidence carries the original execution
identity and current sample time, an exact retry keeps that identity, unknown named
targets reject before world creation, and altered payloads reject before dispatch.
The 18 existing gateway regressions pass. Thirteen contract tests pass. Scoped
Ruff, Rust hub/API test compilation, descriptor build and breaking checks pass.
Generated bindings were regenerated from source; draft descriptor 34 is not a
protocol release. The initial failing test and retained command receipts are in
[evidence](evidence/native-lift-transport-20260917.json).

This is a native transport tracer. Canonical G1 profile admission and bootstrap
explicitly reject lift, and canonical observation admission rejects joint readings
until the corresponding sensor/effect-verifier slice is implemented. Local
COMPLETED does not create an Outcome, canonical custody, or construction success.
No new operative Cedar policy or LIVE lift was activated. Full root gates and
independent review are pending at the combined freeze.
