# Full construction scene and declared transport limits

This bounded SW-16/SW-18/SW-32 increment prepares the existing original 34 CAD
parents and 96 requirements for the connected launcher. It adds an immutable
`construction-full-v3` tuple and `construction-full-worksite-v3` asset package;
older tuples and assets retain their bytes. No policy activation or LIVE call
occurs here.

The tuple declares a 0.08 rad/s single-custodian loaded yaw cap, 0.05 m/s single
reverse stock escape, and 0.10 m/s cooperative loaded travel. Ordinary single
loaded travel retains 0.12 m/s; cooperative yaw retains 0.15 rad/s. The controller
checks the finite lower single cap and records it in its versioned checkpoint.
Legacy tuples default to their prior 0.15 rad/s cap. Finite actuators, collision,
proximity/braking margin, stopped dwell and outer pose acceptance remain intact.

The actual full-v2 default-start diagnostic reached the original rack-01 base,
picked it, traversed the north and worksite corridors and placed it at the final
floor target at tick 135365. The first normal-speed escape and turn correctly
stopped on predicted proximity to the adjacent original rack base. New bounded
commands using 0.05 m/s escape and a diagnostic 0.08 rad/s yaw cap completed.
Those diagnostics motivated this explicit v3 tuple; they are not a clean v3
qualification. A fresh v3 run from the original seven starts and all 38 bodies is
running separately and its result will be retained without upgrading failures.

The full visual bundle contains every one of the 81 streamed body identities,
111 compiled primitives, and 28 compiled CAD meshes. A separate immutable
`fixed-visuals.glb` contains the nine actual native world-fixed service shelf,
cradle and charger primitives. The viewer loads this optional standard GLB in
the scene frame; snapshots remain the sole source of moving body poses. The
original static recipe, RAD, collider, probes, navigation and rights bytes are
copied exactly. Repository-authored battery/service primitives retain the same
Apache-2.0 provenance as other synthetic mechanism primitives.

The generator now supplies the imported normalized scene-package digest, distinct
from the static XML digest, so production `validate_scene` stays strict. Actual
importer/bootstrap regression first failed with `IMPORTED_SCENE_MISMATCH` and
then passed. Five native/material/route checks passed in 4.612 s, including all
81 body names, actual compiled primitive/mesh agreement, original catalogue
membership, importer/bootstrap and modified fixed-visual refusal. Three existing
GLB exporter tests passed in 0.524 s. Scoped Ruff and diff whitespace checks pass.
Exact logs are retained under `tests/swarm/full_material/evidence/scene-v3`.

The exporter initially lacked the already-installed local `three` resolution;
using the existing root dependency links corrected the worktree setup without a
download or dependency change. The UI build initially lacked the existing root
protobuf package link; the corrected build result is retained with the evidence.

This is scene/material/component evidence, not a complete installed NativeRun,
canonical Verified construction Outcome, six-worker useful concurrency, final
evaluator acceptance, or headed visual QA. Parent integration owns root
`just fmt`, `just lint`, `just test`, independent reviews, connected qualification,
and exact candidate approval. No acceptance gate is waived by the new package.
