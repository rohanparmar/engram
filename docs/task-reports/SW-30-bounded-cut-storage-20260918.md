# Store complete native cuts within the existing capacity

A read-only check of 17 retained full-v10 cuts found 63,324,886 bytes: each was
about 3.7 MB. The unchanged 512 MiB storage cap could hold at most 144 cuts at
the smallest observed size, while the full installed plan has 743 bindings.
That is a concrete capacity mismatch; the first 24-stage parent still fits.
This bounded follow-up preserves every complete cut and both existing limits.
It does not complete SW-30 whole-world restore acceptance.

The [private storage contract](../campaigns/swarm-demo/native-cut-storage.md)
defines a versioned gzip6 envelope for new full-v6 cuts and a shared bounded
reader for old and new bytes. Reports hash stored CAS bytes; the envelope also
binds exact decoded bytes and SHA256. No accepted address is replaced, no physical
or policy limit changes, and no old checkpoint becomes resumable.

All 17 original cuts round-tripped byte-for-byte under measured gzip1/6/9 and
zlib6 probes. Gzip6 averaged 355,520 bytes, maximum 358,875. A linear estimate
including observed command-history growth projects about 354 MiB for 743 cuts;
that is an estimate, not full-mission acceptance. Five warm-cache read passes
measured 17-cut medians of 27.235 ms for legacy raw and 42.903 ms for gzip6.
The constant-current-size 743-cut projection is 1.875 seconds; future growth and
other gateway work are excluded, so the unchanged operation deadline still needs
scale qualification.

The public actual-World/CAS test first failed against the old storage bytes in
0.008 seconds, then passed with exact old/new round trips and retained original
addresses. Malformed tests cover oversized/incorrect decoded lengths, bounded
expansion, bad inner hash/CRC, truncation, junk, multiple members, unknown version,
legacy framing and stored CAS tampering. The first native setup correctly refused
a standalone park binding with STAGE_REQUIRED; only the fixture was changed to
the already-supported standalone navigate-to-park-zone command.

The final nine tests passed in 8.563 seconds. They include a real authenticated
v6 native terminal report with compressed cut, deletion-by-rename of only its
owned cut followed by UNKNOWN and fresh Grant/Execute refusal, and a sparse owned
storage-pressure fixture proving the unchanged 512 MiB cap refuses a terminal
cut. Four legacy native checkpoint cases also pass, including the exact original
raw marker and durable terminal metadata. Scoped Ruff lint/format and diff checks
pass. Exact source hashes, RED/GREEN/setup-negative logs and size/throughput
measurements are in `tests/swarm/gateway/evidence/cut-storage/receipt.json`.

The coordinator owns integration `just fmt`, `just lint`, `just test` and both
fixed-range review closures. A fresh post-change canonical first parent and
full-scale capacity/deadline run remain pending. No LIVE/provider call, operative
policy activation or full-goal acceptance is claimed.

## Independent review

Standards review of `e2048425...2bab202a` found no hard violation or actionable
smell. It independently verified the three changed source hashes and all eleven
receipt entries, including raw log hashes. The review checked stored CAS identity,
bounded expansion, complete single-member decoding, inner hash/framing, exact v6
opt-in, unchanged limits, DCO and failed-cut refusal. It did not rerun tests.

Spec review of the same fixed range found no blocker in this bounded SW-30 slice:
complete cut bytes remain bound inside the explicit envelope and neither restore
nor authority semantics are inferred. Both reviews leave actual 743-cut storage
and operation-deadline qualification, post-change canonical operation and combined
root gates open. The 17-cut measurements remain explicitly estimates at scale.
