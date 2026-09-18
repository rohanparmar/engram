# Concept visual assets

Retrieved and inspected 2026-09-18. These are presentation assets, not evidence
of robot control, payload capacity, collision safety, physical testing or a
World Labs world. No new runtime package is required.

## Robot geometry

The two robot assets come from Google DeepMind's MuJoCo Menagerie, pinned to
commit `8161bba264d7fa7c99ca301e91e7fb44737676ad`:

- [Unitree Go2 source](https://github.com/google-deepmind/mujoco_menagerie/tree/8161bba264d7fa7c99ca301e91e7fb44737676ad/unitree_go2):
  `robots/go2.glb.gz`, 3,687,216 compressed bytes (7,202,012 decoded bytes). Twelve named revolute joints; 398,432
  rendered triangles, with shared geometry. Source copyright Unitree Robotics.
  [Source BSD-3-Clause license](https://github.com/google-deepmind/mujoco_menagerie/blob/8161bba264d7fa7c99ca301e91e7fb44737676ad/unitree_go2/LICENSE)
  is retained verbatim in `robots/go2-LICENSE.txt`.
- [Universal Robots UR5e source](https://github.com/google-deepmind/mujoco_menagerie/tree/8161bba264d7fa7c99ca301e91e7fb44737676ad/universal_robots_ur5e):
  `robots/ur5e.glb.gz`, 3,118,795 compressed bytes (9,269,488 decoded bytes). Six named revolute joints; 121,783
  rendered triangles. Source copyright ROS Industrial Consortium.
  [Source BSD-3-Clause license](https://github.com/google-deepmind/mujoco_menagerie/blob/8161bba264d7fa7c99ca301e91e7fb44737676ad/universal_robots_ur5e/LICENSE)
  is retained verbatim in `robots/ur5e-LICENSE.txt`.

These sources identify themselves as simplified robot descriptions. Using their
geometry does not establish a manufacturer relationship or endorsement.

Local conversion used Three.js 0.184.0 OBJLoader and GLTFExporter. It preserves
the MJCF visual meshes, body translations, normalized body quaternions, named
joint hierarchy, source home pose, joint axes and limits. It omits collision
geometry, inertial tensors, actuators and dynamics. Vertex merging preserves
normals; no triangle decimation was applied. Source RGBA colors are preserved;
presentation material adaptation uses metalness 0.15 and roughness 0.38.

The GLBs retain source **Z-up** coordinates. The runtime rig rotates them into
Y-up; Go2 additionally faces +Z and adjusts its visible feet to the ground.
Each joint node carries `axis`, `homeRadians`, `rangeRadians` and `sourceBody`
metadata. The UR5e attachment site uses the source wrist offset `(0, 0.1, 0)`.
Its CCD positioning is visual kinematics, with fixed links and bounded joints.
Go2's distance-driven animation is illustrative rather than a validated gait.

## Site surfaces and lighting

The following original Poly Haven assets are licensed under
[CC0](https://polyhaven.com/license), permitting commercial use, modification
and redistribution. Author credit is retained here for provenance:

- [Concrete Road Barrier](https://polyhaven.com/a/concrete_road_barrier),
  Amal Kumar: `site/concrete_road_barrier/concrete_road_barrier_1k.gltf` plus
  its BIN and three 1K JPG maps; 3,750,787 bytes combined. The downloaded
  glTF contains 60,928 triangles, one static mesh, no animation or rig.
- [Concrete Floor](https://polyhaven.com/a/concrete_floor), eye-candy.xyz:
  `site/concrete_floor_{diff,nor_gl,arm}_1k.jpg`, 2,426,059 bytes combined.
  Color, normal and packed ambient-occlusion/roughness/metalness material maps.
- [Overcast Industrial Courtyard](https://polyhaven.com/a/overcast_industrial_courtyard),
  Grzegorz Wronkowski: `site/overcast_industrial_courtyard_1k.hdr`, 1,492,745
  bytes. This is image-based lighting, not navigable 3D world geometry.

Downloads used the first-party public API with the identifying user agent
`Engram-Visual-Asset-Research/1.0`, following its
[API terms](https://github.com/Poly-Haven/Public-API/blob/master/ToS.md).
All downloaded asset bytes matched the API's MD5 values. `asset-hashes.json`
records SHA-256 hashes for the distributed GLBs, licenses and site files.

## Observed validation

Both converted robots loaded in actual Chrome through GLTFLoader, rendered
without page errors, and all 18 named joints moved their visual geometry in a
controlled transform check. Source home-pose bounds were inspected. The rig's
reachable target test measured a 0.000966 m endpoint error; repeated targets
after a different pose reproduced the same result. Go2's initial ground error
was below 1e-15 m, and distance replay reproduced its pose. These are narrowly
scoped visual checks, not engineering qualification of either physical robot.

## Final presentation adaptations

Runtime materials in `robots.ts` darken Go2's body and preserve contrasting metal
joints; UR5e links use neutral metal and blue joints. The carrier chassis, forks,
telescoping pedestals and grippers are original illustrative geometry, not
manufacturer payload configurations. The solar cell pattern is an original
procedural CanvasTexture on the existing CAD panel mesh. The local yard uses
original geometry for its warehouse, containers, pallets and road markings.
The concrete floor uses the downloaded normal and roughness maps with a neutral
base color; its original diffuse map is retained with the asset source but is not
used in the final rendering. No World Labs environment has been downloaded.

Robot GLBs are losslessly gzip-wrapped with a zero timestamp to stay below the
repository scanner file-size limit. The browser uses native DecompressionStream
and checks the decoded size before GLTFLoader parsing. `asset-hashes.json`
retains compressed and decoded SHA-256 identities; decoded bytes exactly match
the source used for the recorded film. Unsupported decoding or failed loads
enter the existing scene initialization error path.

The barrier glTF JSON was reformatted by the repository formatter without
changing model content or resource references. Its retained hash describes the
formatted distributed file; original download MD5 evidence is separate.
