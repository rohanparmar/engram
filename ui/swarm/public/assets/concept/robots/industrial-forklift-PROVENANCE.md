# Industrial carrier asset

This is an authored unmanned adaptation of **Forklift by Cole Biesemeyer**, distributed by **OpenRobotics** on Gazebo Fuel, **version 1**, under **CC BY 4.0**. It is concept imagery, not a manufacturer product configuration, autonomous execution record or physical load qualification. Retain the attribution, license link and change notice in accompanying delivery/publication material.

- [Pinned source GLB](https://fuel.gazebosim.org/1.0/OpenRobotics/models/Forklift/1/files/base_visual.glb)
- [Source model and license metadata](https://fuel.gazebosim.org/1.0/OpenRobotics/models/Forklift)
- [Creator attribution in model.config](https://fuel.gazebosim.org/1.0/OpenRobotics/models/Forklift/1/files/model.config)
- [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) and [full legal code](https://creativecommons.org/licenses/by/4.0/legalcode.en)

Reviewed on 2026-09-19. The Fuel record declares CC BY 4.0; the source configuration names the creator. The source GLB is 4,013,684 bytes, SHA-256 `0e6c98bca069c38cbe73a8623d28e21c6492949760140253975217210d0ed03a`. There are no embedded external buffers/textures. Exact delivered hashes and dimensions are in `industrial-forklift-manifest.json`.

## Adaptation

The asset retains its native dimensions and source PBR maps. A fixed rotation converts source Z-up/forward+Y into film Y-up/forward+Z. No nonuniform fit or resizing was used.

The 15,492 original triangles were classified as 131 connected geometry islands. The authored rig removes 3,758 triangles belonging to the seat, steering and operator controls, retains 11,734 original triangles, and adds 560 triangles for a sealed controller enclosure and roof camera/lidar pod. No manufacturer logo was added. These sensor fixtures are visual design, not the film's calibrated sensor-evidence source.

Whole original tyre/rim islands spin about their measured X axes. Rear knuckle islands and rear wheels share visual steering pivots. The rear tyre/axle datum moves up approximately 15.7 mm and front tyres down approximately 0.42 mm to touch the ground. This corrects the source static model's contact offsets.

The fork carriage, backrest and two L-shaped tines translate rigidly along the original mast. No fork, wheel or structural member stretches. The fixed mast supports the authored deck range 0.1661835955–0.96 m. The default deck is exactly 0.78 m. The support anchor's local Z is exactly `1.6848948`, exported as `INDUSTRIAL_CARRIER_SUPPORT_Z`. Tines span Z 1.0752955–2.2944944; the backrest ends at Z 1.088. A 0.8 m-deep load centred at the anchor has approximately 0.197 m longitudinal clearance to the backrest.

Front tyres have radius 0.2847163542 m; rear tyres 0.2382291658 m. Signed forward travel rolls each by its own radius. Visual rear steering is bounded to ±0.55 radians. It is not an Ackermann controller or contact-dynamics simulation. The film owns the path and custody events.

The native rear body extends to Z −0.8741 and intersects the previous tiny courier's battery tray. Integration must reauthor the service tray/jig and paths against these dimensions; the loader does not move film objects or silently fit the old footprint.

## Reproduction

The authoring script reads the pinned original and the checked-in connected-island map, verifies its SHA, groups whole triangles, adds the authored retrofit and exports the editable derived GLB. It requires the existing Three.js installation, local Playwright/Chrome and Node.

```sh
node tools/swarm/visual/prepare-industrial-carrier.mjs \
  --input /path/to/pinned/base_visual.glb \
  --output /tmp/industrial-carrier-rebuild \
  --playwright /path/to/playwright/index.mjs
```

The reproduction run produced the identical native GLB SHA-256 `d4e439347814fe5edf9477b3fb3aab51f22c5092742243e39b0c6238274af767`. For the committed gzip archive, Python's standard library was used with compression level 9 and `mtime=0`; decompressed bytes remain the authority. The runtime pins both the committed archive hash and decoded GLB hash before parsing, checks lengths, disables redirects and reuses the self-contained GLB validator.

```sh
python3 - /tmp/industrial-carrier-rebuild/forklift-rig.glb /tmp/industrial-carrier-rebuild/industrial-forklift.glb.gz <<'PY'
import gzip, pathlib, sys
pathlib.Path(sys.argv[2]).write_bytes(gzip.compress(pathlib.Path(sys.argv[1]).read_bytes(), compresslevel=9, mtime=0))
PY
```

## Review and limits

Actual browser rendering verified embedded PBR texture loading, native proportions, grounded wheels, removed operator parts, visible retrofit, rigid deck movement and rear steering at 0.3 radians. Views and exact posed mesh AABBs at deck heights 0.78, 0.8025 and 0.96 are retained in the delivery asset study; `industrial-forklift-runtime-validation.json` contains the machine record. The 0.8025 diagnostic pose is not the accepted default.

The seven Node tests parse the real GLB and verify dimensions/contact, rigid support movement, deterministic wheel travel, compressed and transparently decoded asset integrity, and rear steering. Node's image decoder is stubbed only for those geometric checks; texture appearance was reviewed separately in the browser. No real-hardware, payload, commissioning or autonomous-operation result is claimed.
