# SW-30: composed original-host seal qualification

Clean integration revision `30c857d4cccaff998fe743b1e605d27de13324ee`
combines PR #286's native Freeze and report matcher with the reviewed
original-host canonical seal and additive v19 material. The actual native and
owned-Postgres seal/recheck case passes in 3.76 test seconds, 15.946 wrapper
seconds. All 251 before/after source digests match that exact Git revision;
the packet retains ten original public Events and native/seal receipts.

The first invocation passed a relative evidence directory. Cargo resolves it
from the crate directory, so the fixture failed writing its private runtime
pointer before starting the native host. The unchanged source passes with the
absolute evidence directory. Both invocations and the original failure remain
in `tests/swarm/restart_full/evidence/seal-composed-30c/receipt.json`.
Database connection records, private runtime pointers, credentials and native
capsules are excluded. Both owned runtime lifetimes finished cleanup.

This qualifies the composed original-host sealing path. Replacement-host
recheck, resumed authority, complete recovery and full construction acceptance
are not established by this case. No LIVE provider call or policy activation
occurred. Root fmt/lint and final combined root test remain separate gates;
the ongoing f857 root test is an earlier revision.
