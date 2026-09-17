# Native construction visuals

Prepared simulation asset, extending the original authored worksite with 28
loose CAD parts. The package contains 49 body nodes: 21 robot bodies and 28 part
bodies, with 42 robot primitives and 28 CAD meshes. It makes no assembly,
custody, verified Outcome, G2, or LIVE acceptance claim.

`robot-visuals.glb` uses the existing `body-visuals` root and `extras.bodyName`
contract. Every body group has identity pose. Native mesh vertices, triangle
indices and each geom-local pose come from `World.visual_meshes()`; body poses
come exclusively from authenticated presentation snapshots. The original RAD,
collider, scene XML, probes, navigation, and rights bytes are unchanged. Curved
robot primitives retain the existing tessellation; CAD display normals are
derived from the exact compiled triangles. Collision cooking is separately
declared in the construction physics qualification.

`native-visuals.json` is offline provenance, not a public runtime asset or an
operational observation. The GLB binds its SHA-256 and the native profile,
model, static recipe, construction, stock, CAD manifest, and cooking-source
hashes. The importer publishes only the eight declared asset files. The
normalized manifest SHA-256 is
`7752c416b38a87ebf3057bbb7e1c1fe51a24406eeee99acfc10f685c00d882dc`.

Reproduce into a new absolute directory using the repository's locked Python
and Node environment, with `PYTHONPATH` including the repository and `python`:

```sh
scripts/mise.sh exec -- .venv/bin/python demo/swarm/assets/author_construction.py /absolute/new-construction-package
scripts/mise.sh exec -- node --test tests/swarm/viewer/visual-export.test.ts
.venv/bin/python -m unittest discover -s tests/swarm/viewer -p test_construction_assets.py
```

The actual native/GLB test compares all 5,856 CAD vertices and 5,248 triangles,
local frames, body identities and static bytes, then exercises the real asset
importer and changed-mesh refusal. The exporter also retains the original G1
GLB byte hash and refuses invalid indices, duplicate bodies, nonfinite float32
coordinates, missing cooking hashes and bounded input violations. These are
component checks; the connected launcher and visual gate remain coordinator
integration responsibilities. No model call or policy activation is involved.

The retained `tests/swarm/viewer/evidence/construction-export-review.tar.gz`
packet (SHA-256 `3b12cb92d3d5c42b756ad25c58037b1f44b70ad4a0e784fbd7f6eafbd7b3c440`)
contains both red attempts, 14 command receipts and source preimages. Final
checks: nine viewer/exporter tests passed in 0.819 s, two native/importer tests
in 2.685 s, UI build in 2.151 s, and scoped Python format/lint passed. A separate
authoring run reproduced all ten generated files byte-for-byte. All eight
original G1 files match the base commit. Root gates and independent reviews
are coordinator work; headed construction browser evidence follows separately.
