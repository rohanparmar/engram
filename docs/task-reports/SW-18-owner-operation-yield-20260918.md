# Yield the launcher owner between completed operations

The actual full-v7 first-parent fixture repeatedly verified stage zero but could
not admit the next stage within the unchanged two-second HTTP deadline. Scoped
instrumentation confirmed `TimeoutError` while waiting for response headers.
The delivery loop held the shared owner across a complete work sweep. Even one
completed stage consumed 978–1077 ms per sweep; the next mutation then finished
its scope check 1535–1838 ms after arrival, before sampling and admission.

The launcher now releases the owner mutex between complete owner operations:
driver poll, work-page read, result read, observations, recovery-history read,
verification, and presentation read. Each existing owner operation retains its
own full transaction and current admission/authority checks. Recovery's entire
paginated history read remains under one guard. No cache, canonical state,
original identity, evidence, HTTP deadline, lease or physical bound changes.

The unchanged actual 24-stage fixture is the regression: production authenticated
HTTP calls run concurrently with the actual native driver, signed collectors and
owned PostgreSQL owner. Before the change, four retained runs and one timing run
failed at the second-stage request. With the change, stages zero, one and two
have already reached canonical VERIFIED and exact original Outcome retry; the
full run is still active. This is an incremental implementation checkpoint,
not a complete parent or campaign acceptance claim. Strict release inspector
library Clippy passed in 33.35 seconds. Runtime unit checks are running.

The narrow timing logs, failed transcript and in-progress canonical snapshot
are retained in `tests/swarm/full_material/evidence/owner-yield/receipt.json`.
Temporary diagnostic code was removed before the corrected binary build.
Independent Spec review found no blocker in the exact runtime file; Standards
review and final actual evidence remain pending. Root gates remain coordinator
owned. The driver poll still holds one full sweep; many completed stages must
be qualified by the full run rather than inferred from this narrow progress.

Six focused release runtime tests passed after this checkpoint: paired-cut
overlap/gaps, bounded maximal capture dwell, same-execution UNKNOWN recovery,
unsuccessful-terminal refusal, bounded durable retry identity, and fleet
presentation's refusal to infer goal completion from partial progress. Their
exact output is in `runtime-tests-receipt.json`; it supplements the actual
concurrent HTTP/native fixture and does not replace its eventual outcome.
