# Hosted validation evidence materialization

The preparer's original 257 encoded members, README, scripts, handoff and receipts
are preserved byte-for-byte. Top-level raw receipt JSON files have the suffix
`.json.txt` so the repository formatter cannot reinterpret recorded bytes.
Original references to `READBACK.json`, `DECODED_SECRETS.json` and `HANDOFF.json`
therefore correspond to `READBACK.json.txt`, `DECODED_SECRETS.json.txt` and
`HANDOFF.json.txt` here. No original member is omitted or decoded into executable
repository source.

`INDEX.prepared.json.txt` retains the original authored index exactly. `INDEX.json`
is its repository-format representation; recorded preparation hashes still refer
to the original. The same lossless members and authored-control hashes can be
verified using `python3 verify.py.txt /path/to/this/packet`. The verification does
not need original absolute source paths. Existing 519 evidence artifacts and
the earlier 47/149-member packets remain unchanged.

The preparer's readback and secret scan are explicitly historical, not independent
final review or hosted full acceptance. New materialization checks are recorded
by the delivery owner. The later success-only PostgreSQL clone cleanup has a
separate [evidence index](../m0-002-pg-case-storage-20260912/INDEX.json).
The root timeout is now a finite 90-minute job allowance; the original 30-minute
timeout and all earlier source/run outcomes remain in this packet unchanged.
