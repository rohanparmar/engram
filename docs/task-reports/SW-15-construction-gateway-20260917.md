# SW-15 explicit construction gateway

Status: IN_PROGRESS. This implements the user's bounded full-demo integration
objective under the original swarm campaign; it does not close SW-15 or the
dependent LIVE acceptance.

The Python boundary explicitly admits `command.v5` and `intent.v2`. Stages and
participant authority are rejected on legacy commands/profiles. A single staged
effect carries its primary participant; paired effects carry two ordered robot,
actor, manifest and current revision/resource-fence bindings plus the admitted
partner consent identity. Only the authenticated operator can advance durable
grant fences. Driver dispatch rechecks them. Assignment fences are compared
within a parent task; robot/resource fences are compared across tasks.

The new gateway routes separately qualified paired pickup/place and finite
loaded transport through their native controllers and emits correlated public
readings from both arms. Multi-mate placement remains refused until its native
qualification is integrated. The exact combined construction/service tuple is
an explicit v5 selection; changed scene bytes, mechanism identity or model digest
refuse. No model-supplied paths, poses, authority or success flags were added.

Development red/green evidence, with mutable-worktree checks distinguished from
fixed-source acceptance:

- `python -m unittest tests.swarm.contracts.test_construction_commands` first
  failed all three tests (unsupported v5 and legacy stage field accepted), then
  passed all three. Primary participant fencing was subsequently strengthened
  to match canonical per-robot resource fences.
- `python -m unittest tests.swarm.manipulation.test_construction_gateway`
  first demonstrated an old v3 profile admitting a stage field. The corrected
  initialization/fencing case passed. Actual commissioned pickup/place plus
  the fencing case passed 2 tests in 66.516 seconds, after correcting a test's
  reference to the public grasp-binding field.
- Exact combined tuple admission and altered-scene refusal passed 1 test in
  10.189 seconds. This initializes actual MuJoCo; it does not execute service.
- Command, intent and wire-contract tests passed 11 tests in 0.015 seconds using
  `scripts/mise.sh exec -- .venv/bin/python`; an earlier invocation omitted
  managed `protoc` from PATH and is retained as an unavailable-tool result.
- Changed Python Ruff checks passed. Fixed-source regression, two-axis review,
  root fmt/lint/test and canonical v5 acceptance remain pending.

Exact development commands/logs are retained under
`~/.local/share/engram/swarm/resume-20260917/validation/`, including
`construction-gateway-v5-first`,
`construction-gateway-v5-corrected-assertion` and
`construction-command-intent-wire`. No new LIVE allowance or policy activation
was used. Native routing code alone does not establish cooperative canonical
custody, full assembly, operational inspection or final CAD acceptance.

Fixed `ca0c253b` regression passed 8 tests in 98.943 seconds (101.237 seconds
including the wrapper), including actual staged pickup/place, exact execution
retry, legacy rejection, durable fences and exact combined tuple admission.
Independent Standards review identified ambiguity in a fresh v5 robot fence.
Fresh v5 initialization now requires the explicit sentinel 1; subsequent
assignment fences remain per parent task and participant fences remain per robot.
The actual native refusal/regression passed in 6.695 seconds. This does not
restore prior authority into a newly created World.

The explicit v5 gateway now carries every declared additional CAD mate into the
native controller and emits observation.v4 with fresh per-mate binding, latch,
contact, alignment and support readings. The native qualification/observation
tests passed 2 cases in 7.590 seconds, including foreign-part mate refusal and
compiled connector reassignment. Earlier development attempts exposed fixture
connector naming and idle test-client timeouts, corrected without runtime changes.
Legacy profiles still reject additional mates. Full canonical placement remains
a separate acceptance obligation.
