# Loose CAD stock in the native world

This bounded SW-04/SW-06 construction slice loads the original 28 CAD parts as
actual independent free bodies beside the seven robots in the authored worksite.
It has deterministic native evidence, not G2, LIVE, manipulation, assembly or
canonical Outcome acceptance. The coordinator assigned this slice before the
full task dependencies were complete. Preparation base is
`06574061e7c01008293d9fc2396fefb2f86113a2`; branch is
`task/SW-06-construction-parts`.

The exact scope comes from [BUILD_PLAN](source-v1/BUILD_PLAN.md) §§2/5/7,
[SIMULATION_AND_SERVICE](source-v1/SIMULATION_AND_SERVICE.md) §§1–3/6,
[VIEWER_AND_ASSETS](source-v1/VIEWER_AND_ASSETS.md),
[INTERFACES](source-v1/INTERFACES.md) §§1/4/6/7/9 and SW-04/06/09/10/14–18
in [TASKS](source-v1/TASKS.jsonl). The 28-part denominator and original frozen
CAD goal are preserved. The [CAD qualification](cad-qualification.md) remains
the source for the original STEP package, BOM, 28 mates and 96 predicates.

## Trusted construction interface

```python
from pathlib import Path
from engram_swarm.sim import World, load_profile
from engram_swarm.sim.construction import Construction

stock = Construction.load(
    Path("demo/swarm/cad/design-v1/export"),
    manifest_sha256=trusted_cad_manifest_sha256,
    stock=trusted_stock_bytes,
    stock_sha256=trusted_stock_sha256,
)
world = World(
    run_id, epoch,
    profile=load_profile("demo/swarm/physics/construction-v1/profile.json"),
    static_scene_mjcf=trusted_static_recipe,
    static_scene_sha256=trusted_static_sha256,
    construction=stock,
)
```

These are trusted host constructors, not model tools. The importer-backed reader
checks the exact original manifest and all 41 artifact hashes/lengths using
bounded nofollow file access. OCCT opens a private copy of those verified bytes.
All 28 STEP solids are independently reimported and checked against the existing
typed CAD Part dimensions, volume, center of mass and inertia. The eight distinct
templates share cooked geometry; every instance retains its own native body,
free joint, CAD mass/inertia, connector/grasp sites and local part name.

Stock poses use meters, Z-up and xyzw quaternions. The stock recipe requires
exactly 28 unique known parts, finite unit poses, separated bounds inside the
existing stock zone and a 10 mm initial floor gap. The native constructor also
refuses initial contacts involving a stock part, including contact with a changed
static obstacle. These initialization poses differ from the CAD design overview
and final assembly targets. There are no per-frame part/base pose writes,
attachments, custody grants, enabled latches or assembly-success flags.

The world still owns one MjModel, one MjData and one 500 Hz clock. The optional
construction profile is explicit; `construction=None` preserves the original
G1 composed model SHA-256
`5e7fd0423c35a5eb4970b5a16b657b1cf63d93e3a79a38a5ffb154fac402ee98`.
The existing G1 profile, CAD package, robot mechanics and controllers are unchanged.

## Geometry, sensing and private state

Visible meshes are tessellated from STEP with 20 micrometer absolute deflection.
Collision geometry uses native planar sections, triangulated at 0.2 mm absolute
deflection, extruded into convex triangular prisms. This retains the original
holes and frame openings; a whole-part convex hull is not substituted. Circular
holes have a disclosed polygonal collision approximation. Native probes verify
empty apertures and adjacent solid contact. Volume agreement is bounded at
2e-7 m³; this is not contact/grasp or structural certification.

Each part is bounded at 8,192 visual vertices, 16,384 triangles and 256 collision
prisms. The frozen model has 28 visible meshes, 5,856 vertices, 5,248 triangles
and 1,096 collision prisms. Mass and full inertia come from the CAD solid, not
the visual mesh or collision approximation. The four panels remain 16 kg each.
Connector/grasp sites are native fixed local frames; no equality constraints are
enabled or introduced by this slice.

`World.visual_meshes()` returns the actual compiled native vertices, triangles,
body names, local geom transforms and RGBA. Apply those local transforms and the
same snapshot's body pose. `visual_geometry()` continues to return primitives.
`WorldFrame.presentation` now has 49 names: the original 21 robot bodies plus
28 `part.<part_name>` bodies. Geometry is configuration data, not per-frame data.
The qualifier retains the matching mesh JSON and body roster. A composed GLB,
gateway roster admission and actual headed GPU display remain coordinator work.

Robot observations retain their original local sensor semantics. Contact
selection now uses the native contact-array/root-body map through NumPy before
the unchanged ordered contact-force accumulation. Public output was compared
byte for byte across 100 native ticks/700 samples: 738,405 identical bytes,
SHA-256 `cc7850ae1e78bdb0b12fa96ef5ecbdb52649db3b74a2960406e9dc3e6a9a2cb8`.
No other parts' body identities or private contact records enter worker samples.

The existing private complete native cut includes all part state and the
construction/stock/source hashes. An independent offline MJB + integration-state
reload agrees on the next step for all 49 bodies. This qualifies export only;
it does not add runtime restore, DB checkpoint coordination or canonical effect
verification. Private native arrays and traces must never become model input.

## Frozen bindings and reproduction

| Input or derived artifact | SHA-256 |
|---|---|
| Original CAD manifest | `27a32cf8dad209083a6d983e99ec28deb75c7918c2dd15f3ad6c790d58c1d7a7` |
| Original CAD design | `f1a8edda6aca373e8a0587aab85b6e36572a456f91a5d7bf872b5504b9d3d764` |
| Original CAD goal | `af5f4b8acfd057ae400a10f231681ad2ec8ba89dac8a7854d49096b83bcabb55` |
| Loose stock bytes | `24068c7428283897abe14f329e66ac0d0a912a84f4a62bc43fe9ed856ba0203b` |
| Typed construction profile | `6c0ca0d01f77e5fd5e466080bc863685dd8df27db88cdfd58b6f75d900eae620` |
| Authored static recipe | `5c3697408d63dc53265befcd29d462da5402b9db7966c1fe9b5c5137bebfdf3b` |
| Cooked construction | `198a03f9b3abad5c14f5151578520a7a4a5ba522b0491649a92fead1d47d8d8c` |
| Native model XML | `240de501f2562888f377d19ec14b7277040cb3e45ed6832ca091484929a02a5b` |
| Final presentation mesh JSON | `d415894ab06062af8f5d36af072bd04c14edc1da442e76093c303e0515636ff1` |
| Final part roster JSON | `6f9c0a42fb376cfcf9433beeedc7bed82218cebc24772e0350cf80c6d06c132d` |

The future trusted gateway configuration must bind this complete tuple, including
the new profile, before initializing the world. Canonical part identities,
manifest/source admission and the 49-body presentation roster remain with their
existing owners. `source_profile_sha256` on observations must be the new typed
profile hash; it cannot be replaced with a hash of the descriptive sensor name.
There is no hot profile switch or caller-supplied native state override.

```bash
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.:python:gen/python .venv/bin/python \
  -m unittest discover -s tests/swarm/physics -p 'test_*.py' -v
.venv/bin/ruff format --check python/engram_swarm/sim/construction.py \
  python/engram_swarm/sim/world.py tests/swarm/physics/test_construction.py \
  demo/swarm/physics/construction-v1/qualify.py
.venv/bin/ruff check python/engram_swarm/sim/construction.py \
  python/engram_swarm/sim/world.py tests/swarm/physics/test_construction.py \
  demo/swarm/physics/construction-v1/qualify.py
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=.:python:gen/python .venv/bin/python \
  demo/swarm/physics/construction-v1/qualify.py --output /tmp/new-construction-proof
```

Use the worktree's frozen installed environment; the qualifier never downloads.
The output directory must be new. It retains native model, public sensors,
presentation poses, private state/contact traces and original command IDs. No
gateway, DB, model or policy activation is invoked.

## Observed checks and limits

Final physics regression: 23 actual native tests passed in 33.671 seconds wall
time. The unchanged CAD tests passed 10 cases in 3.866 seconds. Scoped Ruff
format/check passed. Red/green evidence includes missing implementation, collision
mesh-cache over-refinement, initially admitted stock obstruction and missing
native connector sites. The correction clears cached OCCT triangulation before
applying each declared deflection. A shell glob invocation failed before running
tests; the quoted invocation passed and both records are retained.

Final qualification completed 5,600 ticks (11.2 simulated seconds). All 28 parts
fell 10.0006–10.0532 mm and remained in floor contact. C1 and C2 each travelled
about 3.94 m and reached their existing measured completion conditions; both
exceeded 0.2 m/s in 173 sampled frames. This is native controller completion,
not a canonical verified Outcome.

Performance remains below target. The same 500-tick `World.step(1)` measurement
took 11.1288 seconds before contact selection and 2.0765 seconds afterward
(recorded real-time factor 0.0899 → 0.4816). Both used the same 2,518 settled
contacts and identical model. These are local deterministic samples under the
machine's concurrent workload, not a controlled benchmark. The final full trace
run took 25.2050 seconds stepping/capturing 11.2 simulated seconds (factor 0.4444),
with 2.5266 seconds preparation recorded separately. The unchanged 10-second
wall-clock execution lease is not qualified for this construction world.
Further measured model-cost reduction is required before connected execution;
geometry, required behavior, force limits and freshness/lease bounds cannot be
weakened to hide this gap.

Evidence is retained under `demo/swarm/physics/construction-v1/evidence/` as
20 ordered `construction-review.tar.gz.part-NNN` files, each at most 3 MiB.
The adjacent `manifest.json` records every part's size, offset and SHA-256, plus
the reconstructed archive SHA-256
`ce7f047acee7957738e632e2108fb94f5c1802d963e2714bf7c8581eb123cfb1`.
Concatenate parts in manifest order before reading the gzip tar. The original
unsplit manifest remains byte-for-byte in `manifest.unsplit.json`; its source
hashes describe the original qualification, including the pre-split report.
Only storage and this report changed after that qualification. The packet's
684 entries, original native bytes and receipt summary are unchanged. The
packaging receipt retains the original file-size scan refusal and reconstruction
checks; physics was not rerun for this storage correction.

The packet preserves all development receipts, before/after
public bytes, both native traces and source copies. The early obstruction-red
receipt preceded adding the profile file to the capture list; its stock preimage
binds the profile digest, but it is not claimed to have a contemporaneous profile
file copy. Later final checks capture that file. The shell-glob failure also has
no source capture because the runner never started. No receipts are backfilled
as executed acceptance.

`just fmt`, `just lint` and `just test` remain explicitly assigned to the
coordinator on the combined head. No broad gates, shared targets, dependency
changes or external application access were used here. Independent review and
engineering-ledger integration remain coordinator work; this report does not
mark any task DONE.

## Source research and subsequent work

The installed MuJoCo 3.13.0 headers define native mesh arrays, geom transforms,
contact views and complete integration state. Installed CadQuery 2.8.0's
`occ_impl/shapes.py` and OCP 7.9.3.1 bindings were inspected. STEP's mm coordinates
are explicitly converted to SI; geometric inertia in mm⁵ becomes kg·m² using
density times 1e-15. Native independent reimport/inertia/compiled-transform tests
are the version-specific evidence.

The [MuJoCo mesh reference](https://mujoco.readthedocs.io/en/3.3.7/XMLreference.html#asset-mesh)
describes ordinary mesh collision using convex hulls and compiler mesh-frame
processing. That accessible reference is version 3.3.7; the attempted 3.13.0
documentation URL was unavailable, so it is not presented as exact-version
documentation. The installed 3.13.0 behavior is checked directly. CadQuery/OCP
and underlying OCCT licenses are recorded in the
[existing CAD provenance](cad-qualification.md#native-evidence-and-research):
Apache-2.0 bindings and LGPL-2.1 OCCT with its exception. All CAD geometry is
original repository-authored material; dependency binaries are not redistributed.

After performance and trusted configuration/roster integration, SW-15 needs real
bounded lift/arm trajectories, measured grasp/support/custody and public detection
before pickup/carry/release. SW-16 needs both A1/L1 load shares for the 16 kg panel,
synchronized cancel-to-support, predeclared mate constraints and measured
alignment/contact/dwell/release stability. SW-14/17/18 then require the full CAD
DAG, operational inspection, independent final evaluation and six useful
concurrent workers. None is replaced by these loose-stock fixtures or by the
CAD design overview.
