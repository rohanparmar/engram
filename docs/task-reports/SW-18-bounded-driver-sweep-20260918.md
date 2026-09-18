# SW-18 bounded native reconciliation pages

The runtime previously held its shared mission owner lock across every retained
execution in a delivery sweep. This slice releases that lock after each complete
execution reconciliation. It preserves every original execution, native cut check,
current owner transaction, report journal identity, command deadline and HTTP bound.

The fixed source base is `40c4546232a68edfcccebd51ece2de3242fdb856`, containing the
reviewed runtime generation and both immutable replay optimizations. This is an
operator-assigned bounded implementation slice toward SW-18/SW-29, not full demo
acceptance or a policy activation.

## Diagnosis and regression

Production `read_cut` checks on the retained 18-cut and 23-cut failed-parent
packets took median 45.374 ms and 58.790 ms per complete batch. Those measurements
exclude native transport and canonical admission and do not explain the earlier
two-second failures alone.

A timing-only build of the unchanged driver then used an actual commissioned
native World and owned PostgreSQL. With one canonical VERIFIED stage and its
native-terminal successor, three whole polls held the shared mutex for
137.327–156.040 ms; a concurrent waiter waited 137.346–156.012 ms. Driver discovery
took 16–25 ms, and each fresh connection/sample and Reconcile contributed further
native time. The complete two-stage fixture passed in 91.43 seconds. This
measurement confirms accumulated work under the lock; it does not reproduce the
previous large-parent failure or establish a scale deadline.

The test-first regression uses the same real two-stage fixture, a real authenticated
HTTP context read and a private test proxy. It delays each of two original signed
Reconcile replies by 1.2 seconds while forwarding their exact bytes; native physics
continues independently. No observation, report, command or success is fabricated.
The original driver held the lock for 2.541380 seconds and the HTTP client timed
out at 2.002790 seconds. The RED test failed as intended in 80.31 seconds and the
owned database was cleaned. Its failure occurs before the fixture's final canonical
export; retained failure timings and original logs are distinct
from a completed canonical qualification.

The first GREEN kept the complete sweep (2.585192 seconds), but page lock holds
were 1.283408 and 1.279026 seconds; HTTP returned 200 in 1.306111 seconds. Both
original pickup and placement subsequently became canonically VERIFIED, and the
fixture passed in 114.94 seconds. Three subsequent lint findings affected only
fixture spelling/allocation; the final-source rerun is recorded below.

## Preserved contract

`NativeMissionDriver::poll_page` performs fresh authenticated owner discovery for
at most one original request, then the unchanged connect/sample, Reconcile,
current dispatch/grant and signed report admission sequence. Its cursor advances
only through the existing owner read. The runtime starts at zero and follows all
returned cursors before acting on the first dispatch refusal or collecting effect
evidence. It never skips a historical VERIFIED stage's native cut reconciliation.

The existing `poll` interface remains a complete sweep using 16-item pages. Each
owner operation keeps its transaction intact; no authority or verdict is cached.
Later generation, manifest, policy or source changes are rechecked by the existing
owner entrypoints. No request, command, I/O, evidence, retry or lease cap changes.
A single native operation can still exceed the model client's deadline under
other failures: this is bounded lock scheduling, not a universal latency guarantee.

## Final validation and evidence

The final unchanged-source actual suite passed all three cases: HTTP/owner/native
latency in 74.50 seconds, lost-cut refusal in 33.02 seconds and legacy v3
manipulation in 72.83 seconds. The final sweep took 2.554675 seconds, page lock
holds were 1.260354 and 1.272806 seconds, and HTTP returned 200 in 1.281817 seconds.
The lost-cut case retained its historical VERIFIED Outcome while delivering UNKNOWN
and denying both new native Grant and Execute. Original Event export, source
before/after equality and owned database cleanup all passed.

The final release build passed in 115 seconds. Strict release Clippy for the
inspector library and native manipulation test passed in 10.42 seconds.
`cargo fmt --all -- --check` and `git diff --check` passed. The HTTP fault regression
is explicitly selected by `ENGRAM_SWARM_DRIVER_LATENCY=1`; the final runner records
that selection, while the lost-cut and legacy cases use the normal transport.

The public packet is
`tests/swarm/manipulation/evidence/bounded-driver-sweep/receipt.json`.
It preserves source pins, baseline/RED/GREEN outputs, exact commands and hashes,
original admitted fixture Events, owned cleanup and original failed checks.
Private credentials, database configuration and native checkpoint state are excluded.
No native implementation, physical profile, generated contract or source-identity
closure changes. Combined root `just fmt`, `just lint`, `just test`, the original
24-stage construction parent and full mission acceptance remain pending integration.
