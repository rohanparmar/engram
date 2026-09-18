# Preserve original transport identity through terminal settling

The original full-v10 canonical first-parent run verified 16 of 24 stages,
including actual rack-base pickup. Its next carry physically completed at tick
110990, but subsequent odometry reverted to the earlier navigation execution.
The verifier correctly remained UNKNOWN. The complete negative packet and
owned cleanup are recorded in the
[stage scheduling report](SW-18-verified-stage-scheduling-20260918.md).

This bounded SW-09/SW-10 correction changes only native observation correlation.
`World.observe` selects the most recently admitted drive or loaded transport for
that robot from retained native command records. Terminal COMPLETED, STOPPED,
FAILED and UNKNOWN transports keep their original identity. A newer admission
supersedes them; exact historical retries and later status changes cannot reclaim
correlation because selection uses accepted ticks, not updated ticks. Both
cooperative participants retain their shared transport identity. No collector
rewriting, pose/state setter, force, deadline, validity, lease, policy, schema or
verification change is involved. Existing checkpoint implementation hashing
already includes `world.py`, so this change cannot reuse an older implementation
identity.

INTERFACES sections 2–4 bind observations, reports and effects to original
execution/run/time identities; SW-10 explicitly requires wrong-execution evidence
to refuse success. SIMULATION_AND_SERVICE section 6 forbids hiding failures by
weakening physical constraints. This fixes the source identity while preserving
the verifier's refusal and all actual measured samples.

The public native regression first failed after real cooperative panel pickup
and completed retreat: observed `prior-A1` instead of `retreat` (58.492 seconds).
The regression also checks subsequent transport cancellation, historical retries,
paired UNKNOWN after actual peer-grasp loss, and a genuinely newer hold after
physical placement/release. Fixture initial poses and all physical limits remain
unchanged. The added prior hold is itself a bounded real command; no private
state creates the successful motion. Existing combined mounted-pack custody and
loaded-obstacle refusal tests run alongside it.

This checkout includes the separately reviewed full-v11 own-subtree proximity
profile and its finite-input corrections. Those changes are not part of the
terminal identity diff. A fresh full-v11 canonical first-parent run is still
required; a native test alone does not establish canonical construction or full
goal acceptance. No provider/LIVE call or operative policy activation occurred.

The four actual native cases passed in 201.479 seconds. The completed paired
transport retained the same actual poses, velocities and tick as the RED run,
with only the corrected original execution identity. All 15 legacy World cases
passed in 7.241 seconds. Scoped Ruff lint/format and `git diff --check` passed.
Exact compressed RED/GREEN/legacy/static logs and source hashes are retained in
`tests/swarm/full_material/evidence/terminal-transport-identity/receipt.json`.
The coordinator owns full integration `just fmt`, `just lint`, `just test`;
those gates are not claimed by this narrow packet. Preliminary independent
Standards review found no blocker; final frozen Spec/Standards closure follows.

The fresh original full-v11 run at `e2048425` reached 22 of 24 canonical VERIFIED
stages in 857.086 seconds: all 15 approach stages, real pickup and six loaded
carries. Every completed carry passed original-execution odometry/manipulation
verification, closing the observed identity defect. The final carry request then
exhausted the unchanged eight exact operation retries with HTTP_UNAVAILABLE.
The complete test failed in 885.756 seconds (887.574-second harness command).
Parent status remains NOT_VERIFIED with no final goal-requirement credit.

The exact release artifact was
`afb8d18bc30131c0d14b83074043110cecf9d8fa5a7bb59cc01a650418113f98`.
All 1,042 admitted Events, public native originals, complete same-key retry
transcript, live stage-21 owner sample, capacity probes and owned cleanup receipts
are retained in `tests/swarm/full_material/evidence/v11-terminal-identity/receipt.json`.
Its 20,912 payload hashes were verified. The 5,300,594-byte archive is stored in
two ordered chunks below the unchanged repository file limit; reassembly SHA256
is `6a374ee219375d9104a1f3368c5bba6e2003f8db532d200535fecbe541488214`.
All complete UTF-8 non-NUL archive members, including the manifest, were checked
with the unchanged secret scanner before splitting; no findings. Export and
owned database cleanup passed. This negative is not relabeled by the subsequent
checkpoint-storage change; repeated history/replay latency is the next measured
integration problem, with no timeout or retry-limit increase authorized.
