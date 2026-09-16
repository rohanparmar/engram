# Original construction design

This is an authored **DESIGN REFERENCE**, not a completed simulated structure.
The pinned CadQuery 2.8.0 / cadquery-ocp 7.9.3.1.1 recipe creates 28 separate
connected solids: four solar assemblies with base, mast, rail and panel; two
racks with base, left/right side frames, top rail and lower/upper trays. These
are premanufactured parts. Bolts, electrical operation and structural engineering
certification are outside this prototype.

`design-v1/recipe.json` contains original dimensions, material parameters and
prototype tolerances. `design-v1/export/manifest.json` hashes every retained STEP,
GLB, SVG, BOM, connector and goal artifact. The design hash also binds the recipe,
CAD module source hashes, exact toolchain versions and derived mass properties.
The goal hash binds all 96 named requirements to that design.

All geometry is original Engram work under the repository's Apache-2.0 license.
No third-party robot or construction mesh was downloaded or adapted. CadQuery,
its OCP bindings and the native OCCT toolchain remain separately licensed
dependencies installed by the root lockfile; their binaries are not vendored here.

## Coordinate and physics meaning

- Native CAD/STEP uses millimetres with an explicit `MM` STEP unit declaration.
- BOM, connector/grasp frames and caller-facing poses use metres, kilograms,
  seconds, right-handed Z-up, xyzw quaternions.
- GLB vertices/translations are explicitly scaled to metres. Its root applies
  Rx(-90°), mapping scene `(x,y,z)` to viewer `(x,z,-y)`.
- Part origins lie at bottom centre, except asymmetric material distribution
  reflected in each measured centre of mass. Inertias are about the CAD-derived
  centre of mass, expressed in part axes, in kg·m².
- Ordinary parts use a uniform synthetic aluminium density of 2700 kg/m³.
  Each panel uses a uniform equivalent composite density giving exactly 16 kg.
  These are simulation declarations, not measured manufactured products.
- Grasp frames lie on actual exported surfaces. They declare modeled lifting/tool
  interfaces; no CAD query enables a grasp, latch, weld or constraint.
- Mate connector frames are coincident virtual references at the intended join,
  not opposing face-normal coordinate frames.

`Assembly.overview_pose` only arranges the design drawing. Do not use those poses
as runtime state or assembly completion. The trusted run owner must freeze each
assembly's worksite anchor separately. Dynamic renderers must bind individual
part geometry to admitted body poses; they must not substitute `construction.glb`
as a completed physical object.

The mast and rack frames contain openings. Later MuJoCo collision cooking must
preserve them with appropriate primitives/convex pieces. A single whole-part
convex hull would erase those openings. This CAD slice does not cook physical
parts or implement manipulators.

## Rebuild and verify

From the repository root, using its locked, separate virtual environment:

```bash
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python .venv/bin/python \
  demo/swarm/cad/qualify.py --output /tmp/engram-cad-new-export
PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=python .venv/bin/python \
  -m unittest discover -s tests/swarm/cad -v
```

The export directory must be new; the utility never overwrites a frozen package.
STEP headers include export timestamps, so regenerated STEP bytes need not be
identical. Independent native tests check geometry and mass properties and also
reimport the exact committed files. Existing artifacts keep their exact hashes.
See the [qualification report](../../../docs/campaigns/swarm-demo/cad-qualification.md)
for scope, receipts, source research and remaining acceptance.
