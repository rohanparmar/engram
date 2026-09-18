# SW-32 bounded canonical cockpit journal

The launcher previously published an empty event list even after canonical
assignment, Decision, report and Outcome Events. It now reads current mission
state and the most recent 32 original history entries in one authorized repeatable
read and supplies those entries to the existing browser journal.

The owner checks current scope, supervisor/operator identity, generation and
source admission on every read. Each selected entry must have the original
contiguous mission sequence, matching envelope/source/scope identity and valid
registered signed payload. A missing or substituted entry refuses the window.
Older history outside the selected window is explicitly not audited by this read;
complete replay retains its existing stronger checks. Worker reads are denied.
No mutation, HTTP route, protocol, schema, policy or browser authority is added.

Display summaries contain only bounded public labels and task/execution identifiers.
Assignments, Decisions and adapter completion are not presented as verified work.
UNKNOWN stays UNKNOWN. Existing snapshot cursor, scope, epoch and stale-stream
rules remain unchanged; the UI continues to show its most recent eight entries.

Observed development checks: two projection failures followed by two PASS; the
existing real owned-database mission/process and history suite passes with new
scope, worker, stale-generation and selected-gap assertions and unchanged
no-write counts. Inspector unit tests pass. Strict Hub/Inspector Clippy passes
after an explicit-import correction. One real headed G1 navigation run passes
in 25.853 seconds with canonical task VERIFIED and original assignment, Decision,
report and verified Outcome visible in the browser. That screenshot was inspected.
Its original temporary-fixture lifecycle removes video; no retained-video claim
is made for that run. The final display-label cleanup passes both projection
cases and awaits clean-source headed qualification. Actual prior failures and
WIP source status are retained in the public evidence receipt.

This is partial SW-32 implementation, not complete cockpit acceptance: per-worker
energy/health/custody, Inspector links, CAD denominator/overlay, service/incident
camera choreography and full-scene performance/visual gates remain. Full LIVE
and held-out acceptance remain unchanged. No provider or operative policy call
occurred. Final fixed review and combined root fmt/lint/test are required.

## Clean source qualification

At clean `d6ae0aa2`, both projection tests pass and the launcher is rebuilt from
that source. The actual headed launcher suite passes all six tests in 19.213
seconds (24.671 wrapper seconds), with one canonical G1 navigation task VERIFIED.
The frame contains nine original entries at durable cursor 9, including the
verified Outcome. The shorter labels are visible in the inspected screenshot.
All 1,382 recorded source pins are equal before/after and independently match
that exact Git commit. The owned database is removed after its ownership check.
Continuous video is now retained locally (864,745 bytes) with its digest in the
public receipt; final PNG, public snapshot, native terminal reports, source
inventories and exact gate logs are committed. This qualifies the journal slice,
not full construction, full HUD, frame-time performance or LIVE acceptance.
