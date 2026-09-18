# SW-35 shared Engram provenance identities

Clean combined 431ce214 passed root formatting in 5.265 seconds and lint in
74.782 seconds. Root test then failed after 213.085 seconds: its 250-test Python
contract section had one failure, the aggregate source manifest's stale checksum
for gen/manifest.sha256. Earlier checks passed; later root stages did not run.
The original complete logs are retained in evidence/shared-manifest-pins.

An audit of all 740 entries found exactly three outdated shared Engram identities:
the generated bindings manifest, draft-baseline index and inspector.rs. Swarm
carrier bindings changed the first two; the independently reviewed inspector
test key-order correction changed the third. No Homewalk-specific implementation,
schema, operation version, released status or source corpus is changed here.

The existing canonical generator mechanically refreshes these three checksums.
All 740 paths and every non-file metadata field remain identical. The original
failing independent consumer is retained RED, then passes GREEN against the
regenerated identities. No test assertion is weakened, and no generated binding
was hand-edited. This is Engram provenance maintenance for shared files, not a
Homewalk implementation or acceptance claim. Final combined root rerun remains
required. No LIVE call, operative policy or external Homewalk repository changes.
