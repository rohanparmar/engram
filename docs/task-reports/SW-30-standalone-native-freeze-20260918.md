# SW-30 standalone native freeze capture

The unreleased draft47 private operator Freeze operation now captures a complete
native cut without requiring a new terminal effect. The owner stops physics,
expiry, observation capture and dispatch before reading the exact retained
journal and exporting native resting, held-cargo or supported service state.
The bounded standalone v2 capsule includes the original boot/configuration,
request/actor identity, full journal snapshot and complete sorted accepted
execution/latest-report references. It is durably written through existing
atomic CAS before returning its digest. A failed capture remains frozen; the
same identity cannot silently retry capture. Pending generation transitions and
queued shutdown refuse before capture. No new authority is granted.

New-boot attachment rechecks the trusted digest, exact current implementation,
descriptor/configuration, original configuration boot, whole journal and report
set. It stays read-only and frozen, retaining original reports and command keys.
The legacy terminal-cut v1 format and default export-only behavior remain
separate. This is a bounded implementation of SW-30 and source-v1 INTERFACES
section 8; coherent canonical sealing/recheck, new boot/fences and resumed
dispatch still require their independent coordinator integration.

Actual development evidence includes the missing-wire setup error and a
controlled old-owner ROLE_METHOD_DENIED RED. A rehashed boot-preimage corruption
was initially accepted; binding it to retained configuration.boot produces the
expected refusal. An actual native owner queue reproduced shutdown followed by
freeze losing the pending shutdown; the new guard preserves shutdown processing.
Both RED/GREEN sequences are retained. No physics or authority limits changed.

Resting and held-cargo cuts passed, but active-service CLI reopen initially
failed. The retained capsule decoded successfully. Three timed cold-owner
starts failed at 5.01 seconds; lazy trusted-codec import alone cost 1.459 seconds.
Optional restore preparation now loads that module before starting the owner
thread, preserving the 5-second owner and 15-second CLI bounds. Fresh active
service capture/reopen passed at PLACE_OLD tick20000. The nine-case development
run passed eight cases in133.175 seconds; its remaining active-motion test had
incorrectly expected STARTED from Execute's ACCEPTED reply. Polling that same
original execution to STARTED then freezing passed in5.540 seconds, including
waiting beyond the original lease and refusing old Execute/Observe/Cancel.

The packet at `tests/swarm/restart_full/evidence/standalone-freeze/receipt.json`
retains all scanned lossless public logs and three exact source-after pins.
Development source is WIP, with no invented complete before-run inventory.
Root formatting passed in10.394 seconds. Clean fixed-source new/legacy native
qualification and both final review axes follow; combined root lint/test remain
coordinator-owned. Private capsules, database bytes and credentials are not
published. No canonical coherent-restore, new-boot authority, LIVE or full-demo
acceptance is claimed.

The evidence follow-up retains 21 scanned raw/stored pairs. Initial archive
packaging failed because the temporary scanner loader had not registered its
module for dataclasses; the corrected packaging completed before publication.
This did not alter native source. Fixed qualification uses the final committed
source and records complete before/after inventories separately.

## Clean source qualification

Clean4c33691b passed all25 actual cases in450.596 seconds: nine standalone,
six terminal continuation and ten storage/generation checks. All987 before/after
source pins match exact Git bytes; HEAD and working tree stayed unchanged. The
26-pair scanned lossless packet includes the original runner and full inventories.
Active service, held/resting state, expired original leases, corrupted/changed
cuts, pending shutdown/barrier, retained reports and legacy storage behavior are
covered. Independent source Standards review is closed; final Spec/evidence
closure is coordinated separately. Combined root lint/test, coherent canonical
sealing and admitted replacement authority still remain pending. This does not
complete SW-30 or the full demo.

## Post-publication durability failure

A separate test-only follow-up exercises the actual native owner queue and World
when directory fsync fails after the standalone CAS file has been linked. The
file has its correct content hash, but Freeze returns UNKNOWN/unavailable and
retains its failed identity. With the fault removed, an exact retry cannot
recapture or turn that leftover file into success. Physics time and original
STARTED reports remain fixed; old Execute and Observe refuse. The focused case
passes in2.488 seconds with runtime bytes unchanged. This trusted-owner test
covers the storage boundary; it does not independently claim HMAC transport
coverage. Its lossless log and exact source-after pins are in
`tests/swarm/restart_full/evidence/standalone-freeze-fsync/receipt.json`.

Clean fixed692f6572 repeated the post-publication fault case successfully in
2.216 wrapper seconds with988 equal before/after source pins matched to Git.
The packet now retains six raw/stored pairs including the complete inventories
and original runner. Runtime bytes remain identical to4c33691b, whose separate
25-case physical qualification is still running.
