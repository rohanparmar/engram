# Runtime post-merge reconciliation

PR #254 merged the runtime checkpoint into main at
`c20eca0b0ded40c352d2e6261a201eee3f7dd50d` under the operator's explicit
merge-before-check-completion instruction. Exact checks on that clean revision
then returned:

- `just fmt`: PASS, 4.799 seconds.
- `just lint`: FAIL, 46.225 seconds, on fourteen documentation links outside
  MkDocs' documentation root. All fourteen targets exist in the committed
  repository. The correction uses immutable source URLs and preserves the
  qualification claims; its strict documentation checks pass.
- `just test`: FAIL, 179.366 seconds. Its legacy discovery stage passed 249 of
  250 cases; the remaining case found stale shared catalog checksums. Subsequent
  root stages were not run. This is not a complete runtime acceptance result.

The existing canonical generator refreshed the catalog's fifteen stale rows.
All 740 paths and all non-file metadata remain identical. The original sealed
catalog, the prior schema-47 transition receipt and an exact copy of the
pre-refresh runtime catalog are retained. The new pinned transition derives
the current catalog from the original; the scope guard continues checking
every changed shared file and rejecting protected-file edits.

The public scope guard first refused the regenerated but unregistered catalog.
After installing the exact transition pin, all nine foundation cases passed
in 2.475 seconds, including receipt/catalog/shared-file tampering and external
dependency refusal. All nine existing C-02 contract cases passed in 0.220
seconds. These narrow results do not stand for a new combined root invocation.

The [40-entry evidence packet](evidence/runtime-catalog-20260917.tar.gz) has
SHA256 `b11caa9b02ece67a359fd3c115a74f2f7ac07af82daa85142a94c6808d95eb4d`.
It retains the root failures and unrun-stage inventory, generator and scope
red/green commands, six final source copies, the transition helper, and exact
output hashes. The separate documentation packet preserves its original
fourteen warnings and successful strict build. Both packets were reopened and
their retained entries checked.

Exact root checks on a clean combined correction and independent review remain
pending at this checkpoint. No external checkout, operative policy activation,
model call, G1 result or full construction acceptance is introduced by this
mechanical metadata/documentation reconciliation. Hosted CI remains disabled.
