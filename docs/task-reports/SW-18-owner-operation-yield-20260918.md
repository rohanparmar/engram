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

## Frozen full-parent attempt

The actual run finished after 819.109 test seconds (the wrapper receipt records
its own elapsed duration). All 15 navigation stages reached canonical VERIFIED
and exact original Outcome retry. The next `pickup` request and its eight
same-key retries returned HTTP_UNAVAILABLE; no pickup was admitted and the
24-stage parent remains NOT_VERIFIED. No original goal requirement is credited.
The existing 1800-second session and two-second HTTP bound were preserved.

The packet `canonical-first-parent-owner-yield-20260918.tar.gz` retains 301
admitted Events and 3981 public payloads, including all original signed reports,
sensor journals and public native observation bytes. Every payload hash was
checked after archive creation. Its SHA-256 is
`994b7dfd600d2bf923fce1212d201fdb7c92fc4f2e1167cc462def923baeec5b`.
The adjacent final receipt records the exact release artifact, source, command,
cleanup and stage list. This proves the formerly blocked stage-one transition
and longer prefix, while preserving the remaining pickup-admission failure.
The root implementation now has both independent review axes with no blocker;
root regression gates and full-parent acceptance remain separate.
