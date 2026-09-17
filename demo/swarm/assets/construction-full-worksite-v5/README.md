# Full construction scene with separate corner turns

Prepared synthetic native asset for the immutable construction-full-v5 tuple.
Every moving pose comes from actual native presentation snapshots. The 81 body
nodes, 111 body-local primitives, 28 CAD meshes and nine fixed service primitives
come from the exact compiled model; no final assembly or motion is baked in.

Normalized imported scene SHA-256:
`b5b8106f0df9086d8697cb5af96d8ddfd3bb2be72121409999ce5a1b5f421672`.
Profile SHA-256:
`df6ad818f8d6192f48cf0ca8f766adedda9de2c3b748f0a20c641924c5460a31`.
Compiled model SHA-256:
`5a63df51dab1bbffdc1a4e035d9be817bad40d45525f44e93a8f0681945e2751`.
The original static scene XML, RAD, collider, probes and navigation remain exact.
RIGHTS.txt and CAD-RIGHTS.txt cover repository-authored Apache-2.0 geometry.

Reproduce using the locked installed Python and Node environment:

```sh
python demo/swarm/assets/author_construction.py /absolute/new-package --full
python -m unittest tests.swarm.full_material.test_scene -v
```

Only the nine declared assets are published by the importer. Native JSON is
offline provenance. No hardware, LIVE or full assembly acceptance is claimed.
