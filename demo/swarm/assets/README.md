# Swarm asset inputs

`fixtures/tiny-authored/` is an original, permitted importer fixture: one MJCF
plane, a rights declaration, and a versioned scene manifest. It has no splat,
navigation, robot, service facility, or final-world qualification. Its
`PREPARED_SIMULATION_ASSET` label describes provenance, not acceptance success.

`reference-smoke.json` records the separately cached unchanged upstream GPU
smoke. It contains metadata and hashes only. Upstream binaries and screenshots
are not included; their rights remain unresolved.

Run the importer with the repository's Python 3.12 environment including the
existing `conformance` dependency group (`jsonschema==4.26.0`):

```sh
python tools/swarm/import_assets.py /ABS/scene-package.json /ABS/run-config.json
```

The run config must contain absolute `workspace` and `scene_root` paths,
`allow_dependency_download` as a boolean, positive integer `max_asset_bytes`
and `max_total_asset_bytes` (each at most 8 GiB), and positive finite
`max_scene_extent_m` (at most 100000). Use physical paths without symlinks,
including ancestors; on macOS `/tmp` is a symlink, so use `/private/tmp` or a
physical user-owned directory. The scene manifest may be separate from the
input directory, but every declared asset is read beneath `scene_root`.

The importer never downloads, installs, bakes, or executes assets, even when
the setup-only download flag is true. `source_url` is informational provenance.
Success prints an `IMPORTED` JSON receipt and caches the validated manifest and
exact declared files under `workspace/assets/{scene_hash}`. A runtime should
serve only that returned immutable package by its hash, with data MIME types
and RAD range support. It must not fetch `source_url` or execute asset content.

See [asset qualification](../../../docs/campaigns/swarm-demo/asset-qualification.md)
for the supported preflight subset, errors, observed checks, and remaining
acceptance gates.
