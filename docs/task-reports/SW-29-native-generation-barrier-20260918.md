# SW-29 native coordinator generation barrier — 2026-09-18

This is a bounded component of SW-29 and INTERFACES sections 6–8, under the
user-assigned full-demo objective. It does not complete supervisor replacement,
canonical coordinator recovery, API integration, or whole-stack restore.

The native host now accepts a private authenticated operator-only generation
transition. BEGIN durably closes new dispatch and revokes unaccepted old grants.
Accepted effects retain their original execution IDs, controls and monotonic
lease deadlines. ACTIVATE requires the complete, sorted set of accepted IDs,
latest report cursors and exact report hashes from the same native owner. Missing
or changed reports and missing terminal checkpoints keep dispatch closed. The
trusted coordinator must first reconcile those reports into canonical history;
the native host does not certify that database operation itself.

Configuration, physical bounds, source profile, policy hash and native boot are
unchanged. A new generation requires a new grant. Retrying an accepted old command
only returns retained history; it cannot revive a deadline or submit controls.
Transition IDs bind the original operator and request. Exact retries return the
current durable state, including a later pending transition, without rolling it
back. On a new native boot, only exact prior BEGIN reads are supported: the
retained journal does not constitute a restored World and cannot authorize
activation or fresh initialization over retained effects.

The protobuf addition belongs to the unreleased private demo namespace. Draft
baseline 45 is additive; all four language bindings were regenerated using the
pinned generator. No generated file was manually edited. The native cut source
identity and private manifest include the generation authority state. This is
not a released EMP version or a claim of compatibility with previous-source
native cuts.

Four authenticated native-process cases passed in 19.541 test seconds / 19.727
wrapper seconds on the recorded dirty implementation source. They exercise old
unaccepted grant fencing, complete/current reconciliation, new-generation
admission, original accepted-command deadline expiry, missing checkpoint refusal,
and a real SIGKILL followed by durable pending-state discovery. Earlier generated-
code setup failure, behavior REDs, and a cold-initialization fixture connection
failure are retained. The fixture now opens driver sockets after initialization;
no product timeout changed. A fifth malformed-transition case and complete
gateway regression are pending on the final fixed source.

Required root formatting, lint, full repository test, pinned proto compatibility
and two independent review axes will be recorded below as they finish. The first
proto check correctly rejected a wrongly constructed source receipt; the second
reached its generated-tree cleanliness guard while generated changes were still
uncommitted. Neither is claimed as a passing gate.

There are no provider calls, operative policy changes or LIVE runs in this slice.
Full LIVE acceptance remains 0/3 and held-out acceptance 0/5. The unchanged
1800-second cumulative budget and previous exact candidate approval do not
activate this code or authorize a new candidate.
