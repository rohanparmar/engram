# Bootstrap child lifecycle — Spec closure

Fixed read-only range `dae82ddc25fda1141ca6ec31566727439be5eae1...d2b60291c12a9255bedd5e0cd6d90c75dc534691`: one commit, nine changed test/evidence/documentation files. No tests, builds or repository mutations performed.

**The identified P3 is closed at the actual single cold-read child seam. No new Spec defect or scope creep found.** This is the sequential Spec follow-up to my original report; the independent Standards axis remains separate.

The original finding required owned-file/child cleanup and a deadline with kill/reap. `cold_process.rs:34–57` installs the private-directory guard immediately after successful exclusive creation, before file write/sync/spawn. `:58–72` bounds the child's wait; `:80–88` kills/reaps the owned child on timeout/error before removing only its exact input and directory. `provision.rs:314–328` uses this helper with a ten-second deadline. This respects RUNBOOK.md:33, “It owns only processes it created,” and :35, “never … global kill or delete unknown directories.” No borrowed resources or recursive cleanup are introduced.

Retained actual reds show private material surviving a missing executable and a one-second child ignoring its 100 ms deadline. Greens show cleanup, typed timeout, termination/reaping and successful original database read/rebuild. Final output supports eleven cases in 0.89 seconds plus the separate cold-read child; the standalone timeout returned in 122.730208 ms. No broader lifecycle guarantee is inferred.

Verified archive SHA `7c3aa707f9a6e4cc257e594bc3ad540b790cf98c345dff5847f0e4d6eeb14243`, all 41 artifacts, ten fixed-source hashes, 65 command records/130 output digests and 29 source preimages. Original bootstrap packet and all four production source files are byte-identical across this delta. Private signer inputs are not archived.

The original partial-acceptance classification is unchanged: no operative Cedar approval, authored native composition, canonical effect, root-gate or LIVE G1 completion follows from this test correction.
