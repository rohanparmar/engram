# SW-16 installed full construction material

Status: IN_PROGRESS. Offline candidate preparation, not route qualification,
policy activation, physical dispatch or final acceptance.

The new exact `construction-full-v1` tuple preserves the original 28 stock
poses, all seven default robot starts, ten service packs, charging and energy
models, mechanism v3 and all finite physics bounds. It adds 235 deduplicated named
route zones and six exact floor support targets. The old combined tuple retains
its existing bytes. The registry admits only these two exact digest tuples.

`tools/swarm/prepare_construction.py` accepts a retained private run identity and
emits the public `installed-run-material.v1` document for compiled launcher
validation. It cooks the actual World at tick zero, creates full native manifest
and skill declarations, and retains exact canonical CAD and goal preimages. All
34 parent tasks, 96 goal requirements and original CAD prerequisites remain.
The candidate contains 559 bounded stages, at most 32 per parent, under explicit
execution profile v6. Empty moves remain at most 5000 ticks; loaded and arm
operations remain at most 30000 ticks. Runtime code does not generate routes.

The initial complete-material test failed because the generator did not exist;
the implemented preparation passed in 2.627 seconds. This verifies material
coverage and preimage identity only. The route stages, floor support protocol,
inspection path and exact compiled launcher admission require integrated checks.
The candidate's shorter panel pickup is still unqualified and currently trips a
real load guard; the separate wider pickup/full route remains the positive native
evidence. No material file grants execution authority.

The separate public I1 sensor accessor uses a declared ideal panoramic ray source
one metre above the actual base frame, a three-metre range and real native closest
surface intersections. It reports only the selected assembly's named parts and
mate measurements. An invisible part does not expose its hidden pose, velocity,
support or release state. The public reading contains no evaluator result or
success verdict. Actual original-panel visibility, physical wall occlusion,
out-of-range suppression and unknown-name refusal pass two native component
tests. These test sensor behavior, not final assembled-goal acceptance.
