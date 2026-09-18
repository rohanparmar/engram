# Visual rebuild evidence

Implementation and final capture source:
`fabe4aaa3c0a5c8d5b061a9e3a0dda334b70921c`.

- `delivery-gates.json`, `delivery-lint.log`, `delivery-test.log`: final root
  failures on the preserved old film ZIP, with exact elapsed times and source.
- `camera-fmt.log`, `camera-typescript.log`, `camera-build.log`: passing checks
  for the final camera revision. Empty TypeScript output means success; the
  command's observed exit was zero.
- `viewer.log`: all 22 viewer tests pass at `52906c6b`; subsequent application
  change is the reviewed film camera, with no sandbox behavior change.
- `routes-red.txt` and `routes-contact-green.txt`: original five reproduced
  route collisions and corrected rendered-geometry/contact checks at `52906c6b`.
- `site-props-green.txt`, `site-pallet-gap.txt`: final 420-time route/contact
  probe, including 287 site meshes, and the tighter west-pallet proximity scan.
- `capture-final.json`, `capture-delivery.log`: final 1080-frame capture and raw
  video identity. Earlier `capture.json`/`capture.log` preserve the first corrected
  routes with the fixed camera, which was then reframed for readability.
- `reviews.json`: review axes, exact diff identities, closed findings and limits.
- `gates.json`, `lint.log`, `test.log`, `fmt.log`, `build.log`, `typescript.log`:
  earlier `52906c6b` implementation receipts, retained separately from final ones.
- `earlier-attempts/`: failed root gates before the new robot packaging fix and
  after it; initial missing `clang-format` (resolved from the existing local
  cache); and compressed-loader browser failure/pass. Vite had already decoded
  its HTTP gzip response, so the loader now checks gzip magic before decoding.

The installed pnpm attempted dependency revalidation and rejected unapproved
esbuild build scripts. Its unwanted workspace-config edit was restored. The
existing checkout then used `pnpm_config_verify_deps_before_run=warn` with its
pinned toolchain and existing dependencies; clean installation was not tested.

The [task report](../../../../task-reports/SW-32-concept-visual-rebuild-20260918.md)
is the delivery index for video/source archive identities and review scope.
Sampled geometry and presentation evidence do not establish full physics,
canonical or LIVE acceptance. The user's World Labs environment is not included.
