# SW-22 bounded native qualification

Source: `source-v1/TASKS.jsonl` SW-22 and
`source-v1/SIMULATION_AND_SERVICE.md` sections 5–7. Root assigned this bounded
slice while the dependent canonical integration is still in progress.
This is partial component qualification, not SW-22 or A15 completion.

The pre-agreed seams are native wear integration and World command,
diagnostic and private-checkpoint export. Eight tests pass in 1.806 s:

- Actual effort accumulates wear and reduces actual actuator force. Identical
  commands on an isolated unconstrained 1 kg slide reach 20.0000 versus
  12.1626 m/s after 2 s. Those are **fixture actuator velocities**, not robot
  speed qualifications. The unrelated slide retains 20 m/s and its bounds.
- Actual C1 navigation retains the existing 0.65 m/s command. A separately
  disclosed high-initial-wear comparison travels 0.247053 m versus baseline
  0.960615 m in 2 s. Sampled speeds stay below 0.66 m/s. This comparison uses
  different frozen initial wear, not a hidden mid-run fault injection.
- Idle zero-effort does not age the module. Invalid identity/profile, duplicate
  actuator bindings, wrong tick, nonfinite sample, saturation and native faults
  preserve bounded state or fail closed. No partial profile application occurs.
- The initial profile binds the actual mechanism model. Unrelated actuator
  limits remain unchanged. Private exported MJB limits match wear metadata.
  This is model serialization verification, not successful restart/resume.

The existing 35 physics tests passed in 45.529 s before the final diagnostic
fault guard; the final eight-test run includes that guard. Ruff and diff
whitespace checks passed. Exact earlier REDs, the enum-binding failure, and
GREEN logs are preserved without trimming in the compressed evidence archive.
The adjacent manifest pins the implementation, source/profile bytes, archive
and every log. An early file named `02-green.log` is a failed attempt; its
manifest exit status is 1. The initial tests failed before implementation.

Pending: canonical diagnostic Event/provenance routing, health inference,
eligibility and stale capability leases, impact/thermal models, physical module
exchange, retirement, whole-stack restore, LIVE and campaign acceptance. Root
fmt/lint/test, independent review and campaign ledger belong to the coordinator
checkpoint. There is no new policy activation or use of the LIVE budget.
