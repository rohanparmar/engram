# SW-30 canonical native report matching

A current canonical watermark alone cannot establish that a retained native cut
contains every already admitted execution. This read-only operator API compares
its original boot and complete sorted latest-report reference set with admitted
execution history inside the same repeatable-read transaction used for the
canonical history watermark. Missing/extra/duplicate IDs, changed cursors or
hashes, and a different boot refuse. It also rechecks an expected watermark, so
later finalized outcomes cannot be silently rolled back. It appends no Events,
grants no authority and does not authenticate or restore a native World.

The source is the bounded SW-30 coherent-cut objective in the retained
`source-v1/INTERFACES.md` whole-stack restart contract. Existing Event admission,
tenant/source policy, operator authorization, projection validation and frozen
history hashing remain unchanged. Native authentication, durable combined sealing
and new-boot authority still require their separate integration steps.

The actual native-host plus owned-Postgres test first exposed the missing-set
failure against a delegating stub (21.081 seconds wrapper). Two preceding native
Initialize timeouts remain failures with unclassified cause. After the change,
the actual native test passes positive matching, changed boot/ID/cursor/hash,
duplicate references, worker refusal, stale watermark after VERIFIED and stable
same-key retry (21.341 seconds wrapper). Strict Clippy passes in 18.868 seconds;
Rust formatting passes. Development artifacts and exact source-after pins are in
`tests/swarm/restart_full/evidence/native-report-match/receipt.json`; these are
WIP checks, not a claimed clean source run. Fixed qualification follows.

Root fmt/lint/test at the eventual combined revision remain pending. No policy
activation, provider call, dispatch authorization or full-demo acceptance is
claimed. The ongoing frozen root suite at f857f296 predates this implementation.

Clean fixed `9ad615f2` qualification now passes in18.144 seconds wrapper, with
41 equal before/after/Git source pins. Both source reviews are closed. The
retained development evidence remains unchanged; whole-stack and root gates
retain their pending status.
