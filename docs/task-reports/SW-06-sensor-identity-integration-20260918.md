# Native sensor and terminal identity integration

This bounded integration starts from merged main `2dcd1b03` and combines the
reviewed v11 own-articulated-body ray correction with terminal loaded-transport
observation correlation. The source is frozen at `187dac1a`. The original
34 construction parents, 96 requirements, 89 installed tasks and 743 bindings
remain unchanged. It grants no policy or dispatch authority.

The component commits are `ea470304`, `50c73090`, `336d8b6f` and `e2048425`.
Their integration commits are respectively `f45cd9aa`, `e9ee3b55`, `e360727f`
and `187dac1a`. Evidence-only `c992d60b` became `33e8206f`; its report append
conflicted with the earlier main integration appendix, and both were preserved
under separate headings. Production files merged without conflicts. The exact
`proximity.py` implementation remains part of checkpoint source identity.

Independent Standards and Spec reviews found no remaining blocker in the
sensor correction through `336d8b6f`. Both axes also reviewed the fixed terminal
identity range `4911d1df...e2048425` without blockers. Standards covered finite
inputs on native fast and fallback ray paths, provenance, compatibility,
failure evidence and DCO. Spec covered actual foreign visibility, original
execution identity, immutable admission order, paired custody and unchanged
physical/verification limits. The component reports retain the earlier
findings and their RED/GREEN evidence:

- [Native proximity](SW-06-own-articulated-proximity-v11-20260918.md).
- [Terminal transport identity](SW-10-terminal-transport-identity-20260918.md).

The clean integration checkout uses its own UV environment, pnpm installation
and Cargo target directory. The first offline pnpm installation refused an
unapproved esbuild build script and wrote an incidental `allowBuilds` placeholder;
that placeholder was removed, and installation completed with build scripts
disabled. No repository dependency or root Python environment changed.

At `187dac1a`, `just fmt` passed with no tracked changes. The 23 focused native
sensor, material, route and scene tests passed in 26.126 seconds. The first
`just lint` run stopped at the existing 5 MiB tracked-file secret-scan bound on
the preserved full-v10 negative evidence archive. Its byte-preserving chunk
packaging and complete member validation are documented in the
[stage report](SW-18-verified-stage-scheduling-20260918.md). A complete lint
rerun passed in 121.17 seconds after that packaging correction; formatting
passed again in 6.23 seconds. Exact initial-failure and final-pass logs are
retained in `tests/swarm/full_material/evidence/sensor-identity-integration/`.
Full-root `just test` is not claimed
by this integration lane; the coordinator owns that gate and its known prior
Homewalk failure remains unresolved here.

Fresh original-start native qualification runs in a separate frozen checkout
at `187dac1a`, with the corrected sensor and identity source. The earlier
continuous native run remains frozen at `ea470304` and is explicitly
pre-correction evidence. Neither is a canonical Outcome or full-goal result.
A separate fresh canonical v11 first-parent run is in progress. No completed
canonical parent, full construction, six-worker participation, independent
final evaluator, LIVE/provider run or operative activation is asserted here.

The frozen `ea470304` native run subsequently completed all three initial base
parents and ten stages of `solar-02.base`: 85 original stages in total. At
tick 477900, after 1805.350 seconds, its concurrently admitted battery service
became UNKNOWN with `INVALID_BATTERY_SERVICE.SERVICE_TOOL_NOT_CLEAR`. The
retained native attachment map contained only A1 holding `solar-02.base`;
the public S1 reading reported no attached part. The departure guard at
`battery_service.py` checks the global attachment map, so unrelated A1 cargo
causes this failure. Service admission has a similar global check. This
separate concurrency defect is not changed by the sensor/identity slice.
The World remains stopped at that boundary, with no reset or recovery claim.
Six exact raw/compressed evidence pairs and all 106 reverified source hashes
are recorded in
`tests/swarm/full_material/evidence/v11-precorrection-service-scope/receipt.json`.
Its public canonical service-reading accessor correctly refuses
`RECOVERY_REQUIRED` after UNKNOWN; that refusal is retained too.
