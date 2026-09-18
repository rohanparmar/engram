# SW-30 frozen replacement-host seal recheck

This bounded trusted component rechecks the existing canonical/native seal after
the native process is killed and reopened frozen from its exact private capsule.
It distinguishes the fresh authenticated transport boot from the retained
original boot. It does not activate restored authority, issue leases, resume
simulation, admit reports or expose an operator/model API.

SW-30 and INTERFACES section 8 require a mutually consistent durable cut, original
effect identity, new-boot fencing and refusal behind admitted Outcomes. The new
`FrozenCheckpointHost` supplies trusted credentials and one exact replacement
transport UUID. Its UID must match the original trusted operator connection and
its boot must be valid and different. The existing original-host wrapper keeps
its strict identity check. Both paths validate the reply against the original
sealed scope/configuration/boot/clock/report set, compare the complete cut, and
recheck the exact current canonical watermark before and after authenticated
Freeze. Seal storage version and original bytes remain unchanged. Retained reads
resynchronize file and directory, without rewriting bytes or admitting Events.

The public driver/owned-DB test reuses the actual native kill/reopen capsule
path. The first bridge invocation failed import setup and is retained. The next
actual test reached the refusal stub after restart (RED InvalidStoredState);
the implementation then passed in 5.16 seconds. Expanded native/DB coverage
passes in 5.40 seconds: invalid/wrong/same transport boot, wrong actor, altered
original boot/cut/configuration, stale actor and current-operator stale watermark
all refuse. Exact retries preserve seal bytes, canonical watermark and original
native report identities. Native SQLite bytes remain unchanged across restart
and rechecks. Strict Clippy passes in 5.38 seconds after two test-only lint
corrections; no runtime limit was widened.

The helper strips database/provider environment before starting the native
child. The original-host qualification remains a separate exact test invocation;
the runner accepts a test filter so the two fixtures retain independent evidence.
No native runtime or transport schema changed. Clean fixed-source qualification,
archive verification, both independent review axes and root gates follow this
source freeze. Full restoration activation/new fences, physical continuation,
LIVE and full-goal acceptance remain pending.

## Clean fixed qualification

Frozen `54a249c6def65a3ca8314421d3dfe4748c2a559d` passes the actual replacement-host
case in 5.70 seconds and the separate original-host case in 5.86 seconds. Each
run retains 10 original Events and 251 equal before/after source hashes checked
against that exact Git revision. The five public consumer cases also pass; the
two owned-DB cases are explicitly ignored in that unit invocation and qualified
separately above. Native and database cleanup completes.

Root `just fmt` passes in 6.87 seconds on the final source before commit. Root
`just lint` passes in 241.77 seconds on clean54 in an independent clone with its
literal `origin/main` and all four baseline variables pinned to
`95f16aa19f3e67957cb82798ecc836dfbbf6b5f6`. Both independent fixed-source review
axes closed with no blocker. Root `just test` remains the coordinator's combined
gate; no full-regression result is inferred here.

The public packet is
`tests/swarm/restart_full/evidence/replacement-seal-recheck/receipt.json`.
It retains the initial import failure, intended actual RED, development positives,
test-only lint findings and clean results with lossless hashes. Private native
capsules, credentials and database connection records are excluded. Existing
post-rename fsync failure behavior is source-reviewed; no new Rust OS fsync fault
injection is claimed by this recheck slice. Evidence review follows this packet.
