# SW-02 asset qualification — partial

Checked 2026-09-17 Asia/Kolkata; runtime evidence was recorded on 2026-09-16 UTC.
This bounded slice implements local import and proves the pinned reference
renderer launched on the target GPU. **SW-02 is not DONE.** No distributable
full world has been frozen; A02 has an unresolved rights dependency and A03
has not run. The original tiny fixture is not a substitute for those gates.

## Source and rights

The inspected source is
[isaac-mason/scifi-fetch-quest@187b94b209011b53b9a7fe8ea231b0a95f4a7956](https://github.com/isaac-mason/scifi-fetch-quest/tree/187b94b209011b53b9a7fe8ea231b0a95f4a7956).
The pinned README/package declare MIT and Isaac Mason authorship, while its
[complete recursive tree](https://api.github.com/repos/isaac-mason/scifi-fetch-quest/git/trees/187b94b209011b53b9a7fe8ea231b0a95f4a7956?recursive=1)
does not supply a standalone LICENSE, NOTICE, or individual asset-rights file.
Code attribution, candidate port mapping, and source hashes are retained in
[the notice](../../../third_party/notices/scifi-fetch-quest/NOTICE.md) and
[source map](../../../third_party/notices/scifi-fetch-quest/sources.json).

The world splat, render collider, probes/nav data and character/ship/audio
assets remain **UNKNOWN** for redistribution. A public source repository and
MIT code declaration do not establish each asset's origin or permission. The
reference assets remain in a separate private cache, and none are committed.
Resolve explicit provenance and distribution permission for each chosen asset,
or author a complete replacement world with an attributable rights record.

## Observed unchanged-source smoke

The setup config explicitly set `allow_dependency_download: true` and the full
commit pin. An independent sparse Git checkout under
`/Users/rohanparmar/.cache/engram-swarm-viewer-187b94b/upstream` retained source
and the original pnpm lock; the optional source SPZ was excluded. Setup fetched
the existing runtime RAD, collider, probes, nav and original example assets.
No SPZ, model checkpoint, rebake, paid generation or provider call was used.

The exact lock SHA-256 is
`034817dbc94968b2395b7eb91dd2d3f8dc68825926f44cbcdb4cb1a36e7de1c3`.
`pnpm@10.32.1 install --frozen-lockfile` exited 0. The original `pnpm build`
exited 0 using TypeScript 6.0.3 and Vite 8.1.0; its chunk-size warning remains
upstream behavior. The final complete-asset build also uses Node 24.19.0.
The lock resolves Spark 2.1.0 and Three.js 0.184.0, consistent with the
[pinned package/lock](https://github.com/isaac-mason/scifi-fetch-quest/blob/187b94b209011b53b9a7fe8ea231b0a95f4a7956/pnpm-lock.yaml).

The real headed Chrome 152.0.7977.84 session used an isolated profile, a
1920×1080 viewport, DPR 1, and the unchanged Vite app at 127.0.0.1:5186.
The observed Mac is an Apple M5 Max MacBook Pro, 18 CPU cores, 64 GB memory,
macOS 26.5 (25F71). The canvas reports WebGL 2 and
`ANGLE (Apple, ANGLE Metal Renderer: Apple M5 Max, Unspecified Version)`.
The inspected screenshot shows the source splat world and original mesh
objects. The debug collider/orbit toggles were used for a second screenshot;
no quest skip or completion control was invoked.

The browser blocked every HTTP asset request outside that exact loopback
origin before navigation. Its recorded resource list contained 113 local
resources and no external resources. Console output observed 696154 streamed
splats, 649789 collider vertices / 290180 triangles, and a 25×6×31 probe grid.
RAD requests returned 206 with `Content-Range: bytes 0-65535/249552256`.
Console errors: 0; warnings: deprecated upstream Three.js Clock and shadow-map
mode. This is source-load evidence, not seven-body performance, occlusion,
MuJoCo equivalence, or final-scene visual acceptance.

The downloaded RAD is 249552256 bytes with SHA-256
`403d0b99d122b4ce985017edfb1e96d874c78dfeb9059bf8920c87c4879e3b08`,
matching the pinned LFS pointer. Other asset hashes, hardware details, exact
commands, log hashes, screenshots and their private paths are in
[reference-smoke.json](../../../demo/swarm/assets/reference-smoke.json).
Screenshots remain private because asset rights are unresolved. Source diff
verification exited 0, excluding only expected RAD pointer materialization;
the materialized file was independently checked against that pointer.

The browser close command exited 0. Vite PID 21743 was terminated deliberately
with SIGTERM (exit 143); the stop command exited 0, and no listener remained
on port 5186. The private source/dependency/evidence cache is retained.

Recorded setup failures are retained, not treated as successful checks: the
first checkout failed because git-lfs was unavailable; checkout with disabled
LFS filters plus separately hash-verified materialization succeeded. Two
initial Playwright snippets failed on CLI function syntax and its sandbox's
missing `URL` global. The final function with an exact-origin string check
ran successfully. The installed Playwright skill wrapper targeted an obsolete
MCP binary, so the smoke used explicit `@playwright/cli@0.1.20` instead.

## Local importer contract

`tools/swarm/import_assets.py MANIFEST RUN_CONFIG` uses the existing pinned
`jsonschema==4.26.0`; it adds no dependency or lock. It validates JSON, rights
declarations/evidence, canonical coordinates, file identity and local path
containment, then atomically publishes a content-addressed cache. Success
returns `IMPORTED`; failure returns `BLOCKED` with an error code, reason and
`retryable: false`. No import path performs networking or executes content.

The [runtime schema](../../../config/swarm/scene.schema.json) retains the source
plan's `schema_version: engram.swarm-demo/scene.v1`, field names, units `m`,
Z-up axes, xyzw quaternions and `PREPARED_SIMULATION_ASSET` evidence class.
The source handoff schema is unchanged. The explicit runtime extension
`asset_schema_version: engram.swarm-demo/asset.v1` adds required per-file
`kind` and `rights` plus optional informational `source_url`. Each asset must
declare PERMITTED rights, a holder/license identifier, redistribution allowed,
and a listed nonempty hash-verified `RIGHTS_DOCUMENT`. The importer checks
the declaration and bytes; it cannot independently establish legal ownership.

Required run-config fields are absolute physical `workspace` / `scene_root`,
boolean `allow_dependency_download`, positive integer `max_asset_bytes` /
`max_total_asset_bytes` (each capped at 8 GiB), and finite positive
`max_scene_extent_m` (capped at 100000). The download flag has no effect during
import. Translation and every rotated work-zone box must fit within the
configured ±extent on each canonical scene axis. This bounds declared
metadata only; it does not measure splat/mesh vertices or qualify collisions.

Manifest/config and structured headers/sidecars are bounded to 1 MiB. JSON
rejects duplicate keys, nonfinite values and ambiguous structure. Asset paths
use relative ASCII components, reject case-folded collisions, and cannot
overlap the canonical manifest path. Descriptor-relative `O_NOFOLLOW` walks
reject symlinks in input/output files and all ancestors. Only regular files
are read. Copies are streamed with exact byte/hash checks into a private
stage, synchronized, then renamed under `workspace/assets/{scene_hash}`.
Ordinary failures remove that stage. Existing caches must have exactly the
declared files and hashes; conflicts are preserved and refused. The hash is
SHA-256 of the importer's sorted, compact, finite JSON manifest plus newline.
This asset identity is independent of the protobuf intent wire format.

The conservative preflight subset is:

- RAD0 version 1: bounded JSON header, local contained chunk ranges; external
  chunk filenames refused. This does not decode compressed splat properties.
- GLB version 2: bounded embedded JSON/container layout, no external URI,
  unsupported extension or negative/zero scale. Node matrices are refused
  because hidden reflection/shear is not qualified by this slice.
- MJCF XML: bounded, no DTD/declaration expansion, plugin extension or compiler
  search directory; file references must name listed local assets. MuJoCo
  compilation and physical validity are later gates.
- Probe/navigation JSON: bounded finite data with no runtime URL or extension.
  This does not qualify the probe/navigation algorithm's full semantic schema.
- Rights documents: bounded UTF-8 text. Asset kind/suffix checks refuse
  executable suffixes; cached files are created without executable permission.

SPZ and CAD STEP kind names are reserved but fail
`ASSET_FORMAT_UNSUPPORTED` in this RAD-first importer. Referenced glTF texture
URIs are refused, including absent local textures. Unsupported formats,
external references, invalid transforms, size limits, unknown rights, missing
rights evidence, unsafe paths, missing bytes and cache conflicts all fail
closed. An imported package still requires actual renderer and physics
qualification before mission use.

RAD preflight follows Spark's pinned
[RAD source](https://github.com/sparkjsdev/spark/blob/v2.1.0/rust/spark-lib/src/rad.rs),
and GLB preflight follows the Khronos
[glTF 2.0 container specification](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#glb-file-format-specification).
No upstream implementation code is copied by these independent guards.

## Validation and remaining delivery gates

The public CLI tests use original temporary fixtures and were developed through
observed failing-then-passing checks for exact cache publication, rights,
quaternion norms, MJCF/glTF references, negative scale, rotated-zone bounds,
splat versions, duplicate JSON keys, disguised executable suffixes, missing
recipe entries, cache conflicts, filename collisions and sidecar URLs.
Additional checks cover limits, corruption, traversal, symlink ancestors,
missing local bytes despite a source URL, and local rights evidence.

The direct test command is
`python tests/swarm/assets_import/test_import_assets.py -v` under pinned Python
3.12.13. All 26 tests passed (exit 0). The checked-in authored fixture also
imported successfully with downloads disabled, yielding scene hash
`58d9e613fc8c971595a849ebf7b5d4f106760ec38f3adcb3673e0c8c84fe13d7`.
The runtime schema and fixture passed Draft 2020-12 validation; Ruff check and
format checks passed. The coordinator owns root `just fmt`, `just lint`,
`just test`, task/ledger updates
and the `just swarm-test SW-02` dispatcher; they are not implemented or claimed
by this isolated lane. External Homewalk was neither used nor changed.

Remaining: distributable full-world asset permission or original replacement;
construction/service-space selection; source-to-scene/view basis and scale
tests with real robots/CAD; representative doorway/collision/occlusion checks;
final same-origin immutable/range-serving integration; A02/A03 acceptance and
the later full mission visual/performance gate. A local unit fixture or the
reference's quest animation proves none of those outcomes.

Self-review against fixed base
`5d808cbf78b883e404950777531360502812a8f4` applied both Standards and Spec
axes without spawning further agents, as required by the coordinator. The
Standards pass found and fixed oversized JSON integers escaping typed failure;
the regression now passes. No remaining bounded-import defect was identified.
The Spec pass retains the explicit full-world rights and A02/A03 omissions
above. Root gates, independent integration review, and full task acceptance
remain coordinator responsibilities; this self-review does not substitute for
them.
