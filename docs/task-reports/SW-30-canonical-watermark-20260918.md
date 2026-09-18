# SW-30 canonical mission watermark

This bounded SW-30 slice implements the canonical history half of a future
coordinated restart cut. It does not restore a World, change a boot, renew a
lease, activate a policy or authorize dispatch.

The public owner seam is `MissionStore::checkpoint_watermark`: a trusted current
operator reads one watermark or requires an exact previously retained watermark.
One repeatable-read transaction checks scope, current source admission and
operator generation, replays the complete original signed mission history,
requires agreement with the current projection, and hashes every original
sequence, Event identity and envelope byte. The digest also binds the full
mission scope, run and source-policy identity. Reads page 64 entries at a time;
missing old history, substituted identities and changed projections refuse.
A supplied watermark must match all fields, so any later assignment or finalized
Outcome invalidates an older cut. A returned digest grants no authority and does
not claim to cover unrelated telemetry or every database table.

The first real owned-database test failed because a newer canonical assignment
was incorrectly accepted against the old cut. The corrected owner passes the
owned mission/process and paged-history suite, including role/scope/generation,
altered-digest, database-ahead and old-history-gap refusals with unchanged write
counts. A separate actual native gateway/effect case passes: the watermark taken
before a VERIFIED Outcome is refused after finalization; exact same-key retries
retain the final watermark and original Outcome. The existing physical public
observation and private effect-cut requirements remain unchanged.

Observed WIP gates: owned mission coverage PASS in 25.299 wrapper seconds;
actual native Outcome case PASS in 17.940 seconds; strict Hub library/tests
Clippy PASS in 24.690 seconds; Cargo formatting PASS in 3.451 seconds. An initial
direct formatter invocation omitted the existing tool-cache variable and refused
with `Pinned mise is not cached`; it performed no format. The corrected wrapper
uses the pinned cache. Twenty scanned raw/stored evidence pairs retain the actual
RED, GREEN, test outputs and gate receipts. Fixed-source qualification, both
independent reviews and combined root formatting/lint/test remain pending.

The runtime coordinator must still freeze native mutation, capture this current
watermark, durably seal it with the native/gateway cut, and recheck it before
attachment. Current gateway restore work remains permanently frozen. Explicit
new-boot identity, generation/fence and boot-relative lease reconciliation are
separate required work. This owner read alone is not whole-stack acceptance.

## Clean fixed-source qualification

Clean `c7ff958c` passes the actual mission/process and 70-entry history-gap suite
in 19.612 wrapper seconds, followed by the actual native gateway/VERIFIED Outcome
case in 15.233 seconds. All 1,579 source pins agree before/after and independently
match that Git revision; HEAD and working tree stayed unchanged. The original
runner, full inventories, gate receipts and test outputs are retained in 34 total
scanned raw/stored pairs. Independent Spec source review has closed; Standards
and evidence follow-up reviews are tracked by the coordinator. Combined root
checks, runtime sealing/recheck and new-boot authority remain required.
