# Explicit bounded empty reversals

The full-v3 original-start rack-01 base route completed every stage without a
recovery: final native PLACED at tick 134976, observed at 135000. The recorder
exited 1 after 648.917 s because the extra final observation mistakenly passed a
floor target to the older CAD-mate-only observation argument. That probe error
and original receipt are retained; no all-green qualification claim is made.

Continuing the earlier retained physical World exposed an actual next-parent
failure. Rack-02's first empty leg combined a 180-degree initial reversal, 1.45 m
of travel, and a final 90-degree turn within 5000 ticks. It reached the position
but correctly failed DEADLINE_EXCEEDED before attaining the final heading. A
second such reversal failed in the next leg. No stock pose or achieved placement
was reset to investigate these failures.

The additive immutable construction-full-v4 tuple splits an empty initial
reversal greater than 90 degrees into a separate named in-place turn. Every new
turn and remaining travel command retains the frozen 5000-tick limit and normal
speed/yaw/acceleration/force bounds. Loaded limits remain those declared in v3.
Original 28 stock poses, 34 CAD parents, 96 requirements and prerequisite edges
remain intact. Additional L1 approach tasks earn no CAD requirement credit.

The complete material has 607 bindings and 73 tasks: the original 34 parents,
38 L1 approaches and one battery-service task. Aggregate bindings remain below
the explicit v6 bound of 1024; actual staged parents remain within 32 stages.
The source route lists may also contain the separately owned L1 approaches.
The inspection resource regression confirms all exact qualified mates were
already present in each generated task; no inspection authority change was needed.

The new full-v4 scene is generated from its exact registered native model, with
81 moving body nodes, 111 primitives, 28 CAD meshes and nine fixed service
primitives. Older v1/v2/v3 tuples and scene assets remain byte-identical. The
scene binding continues to use the actual normalized imported manifest digest,
with unchanged strict importer/bootstrap validation.

The reversal regression first failed on the combined leg. Six route/material/
native scene/importer/negative checks then passed in 3.994 s. Exact raw logs,
original v3 probe and its failure receipt are archived under
`tests/swarm/full_material/evidence/route-v4`. The standalone native qualification
runner submits the whole installed plan through public bounded World commands,
stops on any FAILED/UNKNOWN, and records actual presentation frames. It grants
no canonical Outcome or final-goal verdict and never writes poses. A fresh
original-start full-v4 route is running independently; its observations and
limits will be reported as they are reached.

Independent review and root gates are coordinator integration work. Complete
native assembly, canonical acceptance, useful six-worker overlap, headed full
scene QA, and final independent evaluator acceptance remain separate evidence.
No LIVE call or operative policy activation occurs in this change.
