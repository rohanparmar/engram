# SW-32 restore phases in the public journal

The bounded fix preserves the event-driven cockpit across an admitted resting
restore. SW-32 / VIEWER_AND_ASSETS section 4 requires a sparse real event timeline;
SW-30 / INTERFACES section 8 retains distinct BEGIN, COMMIT and activation
acknowledgement. No transition, authority, wire, database or physical behavior is
changed here.

The owner admitted restore Events correctly, but the presentation projector
recognized only mission, plan and execution history. An actual public
`read_presentation` after BEGIN returned InvalidStoredState. Adding the public
read to the two existing owned-DB restore cases reproduces two failures in
0.50 test seconds (69.759 Cargo seconds including compilation). The original
read failure, source diff, original admitted Events and owned cleanup are retained.

The projector now recognizes the existing restore Event type and emits only
constant phase summaries with kind `restore` and an empty subject. BEGIN says
dispatch is blocked; COMMIT says activation is pending; Activated says activation
was acknowledged. It exposes no frozen cut, seal, policy, configuration, boot or
COMMIT material. These summaries do not claim a completed physical effect.
Existing signed schema/source admission, exact scope, contiguous window/cursor,
current actor checks and all UNKNOWN handling remain unchanged.

The same actual tests now pass: two cases in 1.50 test seconds / 16.579 Cargo
seconds. At each of BEGIN, COMMIT and Activated, the public projection must match
the exact expected summary, last original cursor and unchanged canonical state.
The existing interleaved-history, blocked dispatch, stale actor, exact retry,
boot-lineage and UNKNOWN assertions continue in those cases. Development sources
were uncommitted but remained byte-identical across each run. Clean source
repetition and evidence packaging follow this checkpoint; final combined root
fmt/lint/test remain coordinator-owned and pending. No native, browser, LIVE or
complete SW-30/SW-32 acceptance follows from this owner projection check.

## Clean fixed-source repeat

Clean `936204c50d3adb411472579a944aa5c1573e4b33` repeats both owned-DB
cases successfully in 1.44 test seconds / 7.543 Cargo seconds. All 88 selected
before/after source hashes match the exact commit; HEAD and status are unchanged.
Strict focused Hub library/restore-test Clippy passed in 23.08 seconds on the
unchanged source/test bytes, with documentation appended separately. No root
whole-tree lint qualification is inferred from this focused check.

The 389 scanned lossless pairs at
`tests/swarm/viewer/evidence/restore-journal/receipt.json` retain every original
RED, development GREEN and clean run output, including migrations, original
admitted Events, source diffs/inventories and owned cleanup. The first two runs
are explicitly dirty development source; only the last has exact Git-equal
source pins. Database fixture credentials/seeds are synthetic. Both independent
source reviews closed; evidence review and final combined gates remain separate.
There is no native restore, browser or complete cockpit acceptance claim.
