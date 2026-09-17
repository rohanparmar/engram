Spec closure — driver discovery source liveness

Base: 93a26d7f6ba533d6ac972d4f65a9404cf8b353cb.
Head: b4cbf46458689919618d11c4b4707ce5b8f5595b (direct parent, correction-only diff).
Read-only source/evidence review; no tests or builds rerun.

The P2 in `/tmp/engram-driver-work-93a26d7f-spec.md` is closed. No new defect or scope creep found.

INTERFACES §7 requires UNKNOWN to remain until “the original execution reconciles”; §8 requires new authority to reconcile active IDs before new dispatch. The accepted bounded discovery seam therefore requires the current owner candidate and exact driver/source/generation, without unrelated eligibility checks concealing work.

`driver_work.rs:97–103` now selects only the exact profile driver reporting binding. Owner candidate, actor/generation, immutable profile, admitted original request and latest-report lineage checks remain unchanged, as do bounded original-request-sequence pagination and the caller's rescan-from-zero requirement. Discovery still creates no authority, command, report, Outcome or projection change.

`execution.rs:469–549` factors the existing source/key predicate into a shared helper. General `check_sources` retains the same driver/verifier/worker-sensor tuples and event-type values; its current ACTIVE-key, scope and expiry checks are unchanged. Only discovery supplies the single driver tuple. Dispatch and verification retain their stronger source preconditions.

Two actual PostgreSQL reds reproduce AdmissionDenied after natural sensor/verifier key expiry. Greens recover the exact original ACKNOWLEDGED execution and report cursor, while dispatch and verification still return AdmissionDenied and the retained database row snapshot remains equal. The existing current-driver expiry refusal also passes. No old source policy, Event or trigger is edited to manufacture expiry.

Verified archive SHA256 32aa02b8302256813bdc30cc0b7b8911f309b5b5f0dd568a7f45d9848d9dd4f4, uncompressed manifest digest, all172 stdout/stderr receipt pairs, six source preimages and four fixed-source hashes. Final suite:28 passes,8.30s (Cargo13.201s); prior discovery archive is unchanged. Two process-entry helpers are intentionally filtered. Launcher integration, full recovery and SW-13 LIVE/G1 acceptance remain separate and accurately unclaimed.
