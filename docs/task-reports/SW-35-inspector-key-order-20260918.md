# SW-35: exact inspector projection keys across JSON feature modes

The frozen `5e5e7de2` root `just test` run failed after 3135.619 seconds in
`sync_event_errors_returns_strict_exact_boot_projection_and_hides_missing_boot`.
The response contained every expected key, but serde_json feature unification
preserved insertion order while the test expected alphabetical order.

This bounded test-only correction sorts the actual key vector before comparing
all 14 exact expected names. Status, scope, privacy, value and absent-boot
assertions remain unchanged; production response code is unchanged.

## Evidence

The public packet at
`tests/swarm/full_material/evidence/inspector-key-order/receipt.json`
retains exact commands, source identity, raw compressed logs and hashes:

- Clean main `4ce3b3e7`, explicit `serde_json/preserve_order`: original assertion RED.
- Same source plus this correction, explicit feature: all 162 API binary tests
  PASS; 177 pre-existing owned-database cases ignored in this invocation.
- Default-feature targeted assertion: PASS.
- The first command failed before launch because Cargo was absent from the bare
  shell PATH. It was rerun through the pinned repository mise wrapper.
- Root `just fmt`: PASS, 5.827 seconds. First attempt encountered pnpm missing
  dependency setup and its ignored-esbuild refusal; its generated workspace-file
  edit was removed, then pinned `pnpm install --frozen-lockfile --ignore-scripts`
  completed without any source/configuration change. Both attempts are retained.
- Root `just lint` on clean `298cfd13`: PASS, 126.885 seconds.
- Combined full `just test` rerun remains pending.
  The original full run remains FAIL, not replaced by these focused results.

No native, provider, operative policy, acceptance or full construction claim is
made. Full LIVE remains 0/3 and held-out remains 0/5.

## Fixed review

Standards and Spec independently reviewed `4ce3b3e7...932d683a`. Both accepted
the source correction; Standards independently checked all seven artifact
hash/length pairs. Spec identified this report's out-of-doc-tree Markdown link;
the first strict docs gate also caught it. The repository path is now plain
code text and the original failure is retained. Root lint on clean `298cfd13` PASS, 126.885 seconds.
