# Full construction and service scene

Prepared synthetic simulation asset for the exact installed construction-full-v3
tuple. It includes all 81 streamed native body identities, 111 body-local
primitives, 28 CAD meshes, and nine fixed service/cradle/charging primitives.
No pose, motion or success is baked into the moving geometry: authenticated
native presentation snapshots drive all moving bodies.

The imported normalized scene-package SHA-256 is
`316852e5306658a6c4057e6e887b965c1212b65a08f9e0ec732712f927aea631`.
Its static XML SHA-256 remains
`5c3697408d63dc53265befcd29d462da5402b9db7966c1fe9b5c5137bebfdf3b`.
The native profile SHA-256 is
`86f466dadccd412a7217fdff074c739c93ee044521f76fd645aa969f50f84cb5`;
compiled native model SHA-256 is
`2ab57fd1cde13bbfb91773db0e5adcec0495b6ab77ee0a240ed0097dbf9c2720`.

Reproduce with the locked installed Python/Node toolchain and repository plus
`python` on `PYTHONPATH`:

```sh
python demo/swarm/assets/author_construction.py /absolute/new-package --full
python -m unittest tests.swarm.full_material.test_scene -v
```

Native JSON files are offline provenance; the importer publishes only the nine
manifest-declared assets. CAD-RIGHTS.txt and RIGHTS.txt cover the repository's
Apache-2.0 original synthetic geometry; fixed service, charger and battery
primitives are authored in the repository, not copied commercial models.
This package makes no LIVE, hardware, calibration or final assembly claim.
