# Full construction scene with bounded reversal routes

Prepared synthetic native asset for the exact construction-full-v4 tuple. The
81 streamed bodies, 111 body-local primitives, 28 CAD meshes and nine fixed
service/cradle/charging primitives all come from the compiled model. Native
presentation snapshots supply every moving pose; no completed assembly is baked
into this package.

Normalized imported scene SHA-256:
`a59b7ba27378cab5de6f407b7ee2bac2ebaea4686b25cf2ac7dbed4e7c72b604`.
Profile SHA-256:
`b032312ba9335eac151ced41210acada37e0bf912fb8db7a5f3bc5e70278f693`.
Compiled model SHA-256:
`63961844d0205ca6c4939ac62bff3b9985764bc25af7b434d016f5e10b953770`.
The original static XML, RAD, collider, probes and navigation bytes are unchanged.
RIGHTS.txt and CAD-RIGHTS.txt cover the repository-authored Apache-2.0 geometry.

Reproduce with the installed locked Python and Node toolchain:

```sh
python demo/swarm/assets/author_construction.py /absolute/new-package --full
python -m unittest tests.swarm.full_material.test_scene -v
```

The importer publishes only nine declared assets. The native JSON is offline
provenance. This scene does not claim LIVE, final-goal or hardware acceptance.
