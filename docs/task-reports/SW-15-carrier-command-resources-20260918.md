# SW-15 carrier command resource projection

The original canonical carrier attempt verified fork placement and carry, then
failed before arm-follow native admission. Its retained command included C2's
parent reservation although the solo binding's native resource list contains
only A1. Exact original structural replay refused RESOURCE_SCOPE. All originals
and the partial six-operation result remain in the preceding attempt packet.

For explicit execution-profile.v7, new commands now project only robot resources
for the exact current validated participants. All nonrobot task resources remain.
The complete decision snapshot, resource locks, eligibility, Cedar input, current
owner/fence validation, custody and reservations remain unchanged. A1 navigation
does not release C2's parent reservation or grant C2 motion. Native resource
equality and all original limits remain unchanged. Earlier profiles retain their
full-resource behavior.

Stored v7 validation accepts only the exact original full snapshot resource list
or the exact current-participant projection. Arbitrary subsets/extras refuse.
This keeps the already committed failed Requested record readable with its exact
key and bytes; it does not rewrite or redispatch that command. Native still
refuses its original mismatched resource list. A future actual run uses fresh
owned-fixture identities and the corrected newly authored commands.

A regression rebuilds all seven requests from the original 1,677-Event capture
through the actual request preparation and Cedar evaluation, comparing each
command to its unchanged native binding. It reproduced the arm-follow mismatch
in 0.29 seconds, then passed. Final focused checks pass nine cases in 0.49 seconds.
New projected command replay succeeds; changing the retained C2 owner/fence or
current A1 fence refuses, and original full-list history still replays unchanged.
Missing primary/nonrobot resources and unauthorized robot/nonrobot resources
refuse. Joint-to-solo-to-joint projection and legacy subset refusal are covered.
This semantic replay does not substitute for fresh signature/DB/native admission.

The complete Hub library suite passes 158 tests with 22 explicit ignored fixtures
in 0.43 seconds; the new captured-input test is one of those ignores and was
separately executed above. Strict Hub library/test Clippy passes in 13.14 seconds.
Root formatting passes on the final implementation. Initial fixture compile and
schema-selection setup errors, the exact RED, initial test-length Clippy refusal
and dependency setup refusals are all retained. The only Clippy correction
extracts the test's resource-tampering assertions. Automatic dependency workspace
configuration edits were restored; no dependency or generated file changes remain.

Exact source hashes and compressed/raw logs are recorded at
`tests/swarm/carrier/evidence/resource-projection/receipt.json`. Fixed independent
reviews, fresh complete canonical carrier proof and combined root lint/test are
pending at this checkpoint. No full-goal, LIVE or restore acceptance is claimed.
