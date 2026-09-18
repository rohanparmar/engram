# SW-15 actual canonical carrier attempts

Two actual owned-DB/native attempts retain the original carrier-v3 part, installed
energy, commissioned starts, full 34-parent/96-requirement catalogue and 90-task
plan. Neither attempt completes the eight-operation handoff/carry/retrieval slice.
The first attempt at clean `73261869` fails imported scene identity before native
initialization in 5.348 seconds, with zero Events. The exact importer-byte fix
was separately reviewed and integrated at `8a5002e7`.

The second attempt at clean `8a5002e7` canonically verifies six original operations:
A1 pickup, arm-back, arm-handoff, C2 approach, fork-place and fork-carry. Each
verified result was read through authenticated tools and retried under its
original operation key with the same execution and Outcome. The actual placement
onto C2 forks and C2 supported carry therefore have canonical component evidence.
The backend then exits with AdmissionDenied after the original arm-follow request,
before any native grant for that execution. Test failure is retained at 412.563
seconds. Three get_execution HTTP_UNAVAILABLE reads recovered within the unchanged
eight-read bounds; read exhaustion did not cause this failure. Retrieval and final
floor placement remain unverified, parent incomplete, and no requirements are
credited. No provider or LIVE calls occurred.

The native journal contains exactly six accepted grants and 18 reports ending in
fork-carry COMPLETED at tick 69430. All retained sensor Events were admitted.
Read-only replay of the exact retained arm-follow command, configuration and six
prior grants passes wire validation, then refuses RESOURCE_SCOPE: the canonical
lease retains robot.C2 under the parent, while that solo binding's static native
resource list omits it. The diagnostic uses a clock inside the original lease
only to isolate structural validation; it neither grants authority nor modifies
a World. The original live gateway refusal reason was not separately logged,
so this is a reproduced deterministic structural rejection, not a fabricated
transport transcript. Canonical custody and reservations must remain intact in
the corrective slice; native resource equality and original limits stay required.

The packet contains 1,677 original canonical Events, signed observation/report
journals, public native observation CAS, accepted native commands/reports, tool
transcript, all failure/cleanup logs and source snapshots. All 768 first-attempt
and 773 second-attempt source pins were checked against their exact Git commits;
before/after HEAD, clean status, source hashes and release binary hashes match.
Both owned databases were cleaned. Private credentials, database owner metadata,
operation journals, hidden native cut arrays and fixture pointers are excluded.
The archive receipt and per-payload manifest are at
`tests/swarm/carrier/evidence/canonical-attempts/receipt.json`. All 31 complete
text payloads pass the unchanged secret scan; protobuf originals are hashed.

This evidence-only checkpoint changes no production behavior. Earlier native
carrier qualification, owner negative tests, fixture review and context/launcher
checks remain separately scoped. Root gates on the later combined profile
source are separate. Full carrier retrieval, full-goal acceptance, original-start
construction, provider/LIVE campaigns and whole-World restore remain pending.
