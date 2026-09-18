# Industrial service base visual asset

Inspected and converted 2026-09-19. This is an authored concept adaptation of
Clearpath Robotics visual geometry. It is not a manufacturer-approved mobile
manipulator, payload claim, physical execution or hardware qualification.

## Source and rights

[Clearpath common source](https://github.com/clearpathrobotics/clearpath_common/tree/726d7fba367f18e53899d3ac03f0b276380ae847/clearpath_platform_description),
revision `726d7fba367f18e53899d3ac03f0b276380ae847`.
The repository [BSD-3-Clause license](https://github.com/clearpathrobotics/clearpath_common/blob/726d7fba367f18e53899d3ac03f0b276380ae847/LICENSE)
is retained verbatim as `husky-a300-LICENSE.txt`. Preserve its copyright,
conditions and disclaimer with the asset. No endorsement is implied.
`husky-a300-manifest.json` records every downloaded path, pinned source URL,
byte size and SHA-256 plus the converted artifact hashes.

## Conversion and film adaptation

The conversion uses Three.js 0.184.0 ColladaLoader, STLLoader and GLTFExporter.
It assembles the source chassis, four outdoor wheels, motors, suspension,
bumpers and top plate using the inspected URDF/Xacro visual transforms. Source
metric coordinates become Y-up, +Z-forward; the four wheel pivots rotate about
local X. No collision meshes, inertial tensors, controllers or dynamics are
imported. No triangle decimation was applied. Shared repeated mesh buffers
remain shared. Positions are rounded to one micrometer and normals to 0.00001
for compression; this is an explicitly recorded numerical adaptation.

The plate uses original Engram ivory paint; rubber and structural materials are
authored PBR materials. Source livery is omitted. The runtime explicitly disables source vertex colors
on the authored enamel material: GLTFLoader otherwise reactivates a retained
blue vertex-color attribute and tints the ivory plate. The geometry and asset
hashes are unchanged by this material override. Geometry remains recognizable
manufacturer geometry; absence of logos does not imply Engram designed the base.

The stored GLB retains native metric dimensions. Its native visual bounds are
X [-0.330178, 0.349178], Y [0, 0.381129], Z [-0.495200, 0.495200] meters.
The source wheel collision radius is 0.1651 m; measured visual tire radius is
0.168 m including tread. `loadIndustrialBase()` uniformly adapts this mesh by
0.18/0.168 for the film's existing 0.18 m visual wheel radius. This creates an
authored variant, not an assertion about production Husky dimensions.
Returned film bounds are X [-0.353762, 0.374119], Y [0, 0.408352],
Z [-0.530571, 0.530571] meters. Wheel centers are root-local: X +0.303107/-0.28275,
Y 0.18, Z +/-0.274286. The source assembly's lateral asymmetry is preserved.

The optional loader returns `{object, wheels, wheelRadius}`. Parent `object`
to the service robot's root without an additional axis conversion. Wheel pivots
are direct children of that group; their positions are in meters. Keep the
existing articulated arm and a visibly supported mounting adapter. Check the
slightly longer bumper envelope against the service scene before final use.

## Observed validation

Converted geometry was rendered in headless Chrome and visually inspected:
bumper and top plate are attached, rubber treads/hubs are present, and the body
rests at ground level. The runtime loader roundtrip loaded the actual local
gzip asset in fresh Vite/Chrome. It checked four direct wheel pivots, actual
0.18 m visual radius, fitted envelope, and quarter-turn rotation around local X
without changing wheel lateral extent. Recorded in
`husky-a300-runtime-validation.json`. Full service collision/contact and
moving-film review remain integration checks; these asset checks do not replace them.

## Reproduction

Download the `sources.files` URLs from `husky-a300-manifest.json`, retaining
relative paths and checking each SHA-256. Save the `sources` object as
`source-manifest.json` at that source directory's root. Then run:

```sh
node tools/swarm/visual/convert-husky-a300.mjs \
  --source /absolute/path/to/downloaded-source \
  --output /absolute/path/to/converted-output \
  --playwright /absolute/path/to/playwright/index.mjs
```

The converter uses installed Three.js from `ui/swarm/node_modules` and a local
headless Chrome. No paid service, remote rendering, asset purchase or robotics
runtime installation is involved. Browser screenshots and raw downloads are
local research files, not upstream footage represented as Engram execution.
