# SW-32 concept visual rebuild — 18 September 2026

## Bounded objective

The user rejected the first companion film's visual quality and asked for better
assets, design, colors and a coherent world. This revision replaces the primitive
robot presentation, repairs authored motion and records a new full-frame film.
It remains an interactive, local concept simulation. It does not advance the
original campaign's LIVE, canonical, hardware or physical acceptance.

The original 24-second film and editable project are preserved. Passing its
technical checks was insufficient: the world was tiny inside dashboard captures,
dark materials obscured the robots, stock intersected, and the film did not make
material custody legible. The replacement is a separate project.

## Changed surface

- Locally bundled articulated UR5e and Go2 visual models, pinned source revision,
  BSD-3-Clause licenses, CC0 Poly Haven site textures, barrier and lighting.
  [Asset provenance](../../ui/swarm/public/assets/concept/PROVENANCE.md) records
  original and adapted geometry/materials and asset hashes.
- Daylight industrial yard with neutral concrete, graphite equipment and orange
  accents; photovoltaic cell surfaces; larger interactive viewport.
- Measured stock packing, floor contact, rigid courier load attachment, opposite
  panel edge grips, fixed-link arm positioning and isolated approach/exit paths.
- Deterministic camera/scene seek entry at `film.html`, used to capture actual
  concept geometry into the replacement film. `?capture=1` omits the raw scene
  badge because the final composition supplies a persistent concept disclosure.
- Import and sandbox controls remain local. World Labs input is still absent;
  neither the source yard nor the lighting HDRI is a World Labs world.

## Verification and delivery status

At the implementation checkpoint, all22 existing viewer tests pass. New real
browser geometry regressions reproduce the original stock/contact failures and
exercise the corrected scene. Full integrated checks, review, capture and final
film validation are in progress; this report is not an acceptance receipt yet.

### Root gate baseline

The current root failure is earlier than the older Homewalk failure: the
previously merged film source ZIP exceeds the secret scanner's 5MiB file limit.
`concept-film-source-20260918.zip` is 10,544,071 bytes and byte-identical to main
`8a8f0ed14fb1e66b94c25111e058dd4366f905dc`, with SHA-256
`1a4bbf6751e8883af6090bbf869354ea42f31ccca8cd0738311ff1a6e4589bed`.
The original archive is preserved and scanner policy is unchanged. The new robot
assets are distributed as deterministic gzip files below that limit; the loader
supports both raw gzip and HTTP-decoded responses and verifies decoded lengths.

At `840819d27e93d2e00692ade2866b9934adeede07`, root lint exits1 in36.754608s
and root test exits1 in92.887455s. The latter's CI negative-fixture test expects
the GPL policy denial but encounters the old ZIP size error first. Subsequent
root test commands are NOT_RUN. These failures are not passes or new physical
acceptance. Final source results are recorded below when qualification finishes.

### Review-driven corrections

Standards and Spec reviews found and closed premature asset readiness, hidden
mobile mission controls, pale CAD labels, and an asset manifest invalidated by
formatting. At `4c20adaff91ab3b5c3fb4539bbec2de261936cc2`, all13 committed asset
hashes/sizes match independently; decoded robot assets match their originals.
CAD current/ready text contrast measures6.04:1 and5.79:1 in the actual browser.

The first V2 encode is preserved as a superseded preview. Reviewing108 frames
across its complete36-second cut exposed a carrier crossing stored stock and
a return path clipping the lane barrier. Media validators had passed; those
checks did not establish coherent world motion. The authored routes and their
browser regressions are being corrected before final recapture.
