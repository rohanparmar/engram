# SW-18 headed canonical parent failures — 2026-09-18

Two real headed-browser attempts failed the unchanged24-stage original
rack-01.base parent. Neither is a full-parent or full-demo pass.

| Native source | Canonically verified before failure | Failure | Actual unittest duration | Original Events | Equal before/after source pins |
| --- | --- | --- | --- | --- | --- |
|31ad92cb|1/24|s01-A1-navigate uncertain after native deadline|69.265s|90|791|
|experimental82c532ee|17/24|s17-A1-carry uncertain after native deadline|629.569s|556|792|

Both retained inventories were independently compared to their exact Git
commits. The second attempt used the intermediate navigation controller
experiment on the old v12 material; it does not qualify the later immutable
full-v14 tuple. Both used the same retained31ad Rust release binary and UI built
at4ce3b3e7; exact binary/UI identities are in the original build records.
The progress-file elapsed times describe the last completed-stage snapshot,
not the final failing unittest duration reported above.

The browser was connected in DETERMINISTIC/SIMULATED mode with zero model calls.
Both final screenshots visibly show Blocked, Stream connected,81simulated
bodies,5active/2parked robots and an empty journal panel at that snapshot.
Their simulation ticks are16040 and141350 respectively. The error-only console
query reports zero errors and one warning; the warning contents were not
captured. This is actual UI evidence of the failed runs, not a positive headed
mission result or a claim that all journal rendering is qualified.

`browser-negatives.tar.gz` retains688selected public payloads plus its internal
hash manifest: initial/final PNGs and UI snapshots, console query, original
public tool transcripts/progress, build records, owned cleanup results, source
inventories and all646original public Event protobufs. Every selected byte stream
was run through the repository secret scanner; no findings were reported. Event
filenames and payload SHA256 values were independently checked, and the finished
archive was reopened to verify every payload hash and length.

Credential-bearing command inventories and runner source, private workspace
pointer files, SQLite/environment files and private native World state are
excluded. Two original WebMs remain local; their exact paths, hashes and sizes
are recorded in the receipt. Observation CAS is not republished because this
packet establishes the public negative outcome and source/UI provenance, not
complete replay or positive verification sufficiency. No earlier failure is
replaced by a later component result. Canonical full-parent requalification,
original full mission, LIVE and held-out acceptance remain open.
