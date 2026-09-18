# SW-16 mast clearance candidate

This isolated follow-up starts at `2d50a49c` and preserves the original
34 parents, 96 requirements, 28 construction parts, and all original stock
poses. It is still an unqualified candidate. The original v12 World remains
paused at tick 839700 after six bases, 143 stages, one concurrent battery
exchange, and the actual first-mast approach contact failure.

The commissioned reproduction uses the preceding measured A1 pose and low
empty-arm posture before native compilation/ticking. The original mast stock
and geometry remain unchanged. Its original approach reproduced actual
tool/mast contact, including 183.512 N, and stopped. Greater standoff was
unreachable or tripped the existing mechanism overspeed guard; a northern
approach contacted the adjacent original mast. A southern approach completed,
but the old simultaneous low translation/rotation contacted the floor at
17.26 N. All these negatives are retained, including diagnostic filenames
containing `green` that did not actually pass.

The proposed immutable full-v13 candidate scopes a finite empty-tool
clearance, rotation and translation to exactly the four original mast names.
The controller retains workspace, measured contact, axis velocity, force,
grasp and original 30000-tick pickup bounds. A later finite centering move
keeps the held mast's orientation/height and moves the tool to the robot's
lateral center before the unchanged lifted/support-free stable gate. There
are no runtime pose writes. Earlier profiles retain the empty scope default.
Cancellation before attachment was observed stopped without custody; legacy
side pickup/return and actual cooperative grasp-loss checks were separately
observed, with an initial wrong test selector retained.

A separate full-v13-only loaded alignment entry uses the already-existing
15 mm settling band instead of a 5 mm entry that the actual loaded retreat
missed at 7.381 mm. Final 20 mm position, 0.025 rad heading, stopped-speed,
dwell, collision and deadline checks remain unchanged. Actual pickup and
0.05 m/s retreat passed with the new entry before the centering increment.
The next turn failed with one drive wheel unloaded. Wheel commands and
measured velocities agreed; centering improved real two-wheel contact and
turning: the actual 90-degree turn and later corridor legs completed.
The higher-speed westward leg correctly refused with a measured 0.143 m
clearance; a separately identified 0.05 m/s command completed. The new
first-mast route authors that lower cap and exact westbound headings.

The full component additionally commissions only the supporting solar-01
base at its declared final pose before compilation. This is necessary to
exercise the original mast mate and is not original-start mission evidence.
Its new diagnostic corrects westbound corridor headings explicitly; the
old east-facing westward leg is not relabeled as qualified.

`tests/swarm/full_material/evidence/mast-clearance-v13/diagnostic-receipt.json`
records exact lossless compressed originals, their raw hashes and lengths.
Each text artifact was scanned before compression. WIP source pins and
failed imports, selectors, timeouts and physical guards are retained. Private
native state is not included. These diagnostics are not canonical Outcomes,
full-route acceptance, final CAD evaluation, LIVE, or six-worker acceptance.
Root formatting/lint/test and final independent reviews remain pending.

The subsequent diagnostic physically latched the original mast and released
its grasp at tick135200. It entered empty-tool stow at136750 but ended UNKNOWN
at147960, the original30000-tick placement deadline. Public readings retained
active/bound mate, 0.306N actual contact, 5.7e-7m residual and stopped part.
The empty arm saturated its first prismatic joint at its existing lower bound;
preserved tool orientation made the old localX=.75m target unreachable at
actualX=.784989m. The new mast-scoped trajectory uses localX=.85m with the
same height/orientation, 8mm target check, support checks, dwell and deadline.
Earlier profiles and non-mast targets stay unchanged. The diagnostic also
retains a logger KeyError after admission; its continuation retried the exact
same placement key without changing accepted tick or deadline. A separate
previous diagnostic was interrupted inside a step and then failed closed on
MECHANISM_CLOCK; it was not resumed or presented as acceptance.

The final fresh commissioned pickup/carry/place test is now required against
this frozen source. Its outcome, negative support/cancel checks and integrated
root gates are pending. Source profile975f9229 and scene fb41b5bd identify the
new candidate; previous v12 bytes and original first-six route rows remain.

## Frozen-source result at6712083c

The fresh component did not pass: pickup and the first five loaded legs
completed, but final in-place heading stage s22 reached its original30000-tick
deadline at114650. Placement was not reached. The paired cancellation negative
passed; together the invocation reports1 failure/1 pass in488.935 test seconds
(490.533 wrapper). All61 source hashes match before/after. The earlier
diagnostic latch/release is not substituted for this fresh result. A new
read-only instrumented reproduction is running with the same source, targets
and50-tick command boundaries; no controller correction has been inferred.

Two separate frozen-source native cases passed in100.050 seconds: support loss
during scoped stow stays UNKNOWN, and legacy pickup/floor release still passes.
Isolated justfmt passed without source changes after missing-clang-format setup
was corrected. Justlint failed on the known positional origin/main nonancestor
check despite environment pins; an independent clone now pins origin/main to
2d50a49c for the unchanged-source lint/test retry. Its result is pending.
Both fixed671 code review axes closed without blocking findings.
