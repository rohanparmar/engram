# SW-18 reviewed progress checkpoint

This checkpoint preserves completed original two-parent canonical construction
and concurrent finite battery service after API generation replacement, seven
native parents followed by a retained second-mast obstacle, the private restore
wire contract, and a byte-preserving owned-test discovery repair. The complete
reviewed slices are retained without runtime modifications. Both ledgers preserve
the exact main prefix and append every source record. The handoff identifies
current positive evidence, failed attempts and pending work separately.

Both Standards and Spec reviews are closed for the included wire, discovery and
positive/negative evidence slices. The aggregate review found one handoff wording
issue: geometry was measured 100 ticks after the obstacle failure. The correction
retains the speed-tuning hypothesis and does not claim exact fault-tick causality.
The native restore implementation is on a separate branch and is not activated
or included here. Canonical restore integration remains in progress.

On clean `2270c016`, root fmt passes in 5.819582 seconds with no tracked changes and
root lint passes in 147.182464 seconds. Ten scanned lossless raw/gzip pairs in
`tests/swarm/restart_full/evidence/qualified-progress-2270/receipt.json` retain
these gates plus the initial fresh-worktree pnpm ignored-build failure and exact
successful offline frozen setup. No dependency or workspace-policy change is
retained. Later changes are only this evidence and the handoff correction.
The independent full root gate at `f857` remains running at capture with a known
carrier discovery ERROR; its reviewed repair is included, but no full-root PASS
is inferred. The final combined root test remains required.

The original goal remains 28 parts, 34 construction/inspection parents and 96
requirements. Canonical construction credit is 4/96. Model calls remain zero for
the two-parent proof; complete canonical LIVE rehearsals and held-out variants
remain 0/3 and 0/5. This is the regular WIP push/merge the user authorized, not
acceptance or completion of SW-18 or the full demo.
