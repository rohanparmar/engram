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

Frozen implementation: `fabe4aaa3c0a5c8d5b061a9e3a0dda334b70921c`, on
`task/SW-32-visual-rebuild`, based on main `8a8f0ed1`. The source is DCO signed
and pushed. Film delivery evidence and merge provenance follow below.

Delivery PR: [#293](https://github.com/rohanparmar/engram/pull/293). Resolve its
merge commit from GitHub when resuming; later evidence commits change documents
and artifacts without changing the pinned film implementation above.

- All 22 viewer tests pass; strict application and browser-probe TypeScript,
  production Vite build, and root `just fmt` pass.
- Real-browser regression covers 28 grounded, nonintersecting stock parts,
  carrier socket contact, payload rotation, mast clearance, separate cooperative
  grips, reverse seeking, detour/return route changes and offline pose holds.
- Both couriers clear unpicked stock, completed structures, manipulator chassis,
  the actual barrier and 287 site prop meshes at 420 sampled source times:
  75.65–82.5s and 105–119s in 0.05s steps, plus 114.184s. This is sampled
  choreography evidence, not continuous collision avoidance or physics.
- The near-looking west pallet clears the courier footprint by at least 0.407m
  in the tighter 113–115.5s scan; no decorative geometry was moved to hide it.
- Source assets' 13 byte lengths/hashes and both decoded model hashes match.
  A scoped scan of 83 changed/untracked delivery files and the new ZIP text entries
  finds no secret matches;
  this does not replace the failed root scanner below.

Receipts are in the [evidence packet](../campaigns/swarm-demo/evidence/concept-visual-20260918/).
Vite retains its large-bundle warning. No new World Labs scene or LIVE/model
session was used. Clean dependency installation and subjective audio audition
were not performed.

### Root gate baseline

The current root failure is earlier than the older Homewalk failure: the
previously merged film source ZIP exceeds the secret scanner's 5MiB file limit.
`concept-film-source-20260918.zip` is 10,544,071 bytes and byte-identical to main
`8a8f0ed14fb1e66b94c25111e058dd4366f905dc`, with SHA-256
`1a4bbf6751e8883af6090bbf869354ea42f31ccca8cd0738311ff1a6e4589bed`.
The original archive is preserved and scanner policy is unchanged. The new robot
assets are distributed as deterministic gzip files below that limit; the loader
supports both raw gzip and HTTP-decoded responses and verifies decoded lengths.

At final `fabe4aaa`, root lint exits 1 in 39.28692s and root test exits 1 in
100.139013s. The latter's CI negative-fixture test expects
the GPL policy denial but encounters the old ZIP size error first. Subsequent
root test commands are NOT_RUN. These failures are not passes or new physical
acceptance. Earlier failed attempts are retained separately; root checks were
repeated after the completed route and camera changes, not treated as passes.

### Review-driven corrections

Standards and Spec reviews found and closed premature asset readiness, hidden
mobile mission controls, pale CAD labels, and an asset manifest invalidated by
formatting. At `4c20adaff91ab3b5c3fb4539bbec2de261936cc2`, all 13 committed asset
hashes/sizes match independently; decoded robot assets match their originals.
CAD current/ready text contrast measures 6.04:1 and 5.79:1 in the actual browser.

The first V2 encode is preserved as a superseded preview. Reviewing 108 frames
across its complete 36-second cut exposed a carrier crossing stored stock and
a return path clipping the lane barrier. Media validators had passed; those
checks did not establish coherent world motion. Stock ordering/aisles, rear
rack loading, perimeter routes and earlier manipulator waiting positions fix
those cases. A further fixed-camera review lost the detouring carrier; the final
shot establishes the blockage then cuts at 24.2s to a camera following its load.
Standards review closed both route and camera deltas without unresolved findings.
The route review also caught a returning-courier pose jump on scenario changes;
the return path now stays stable and has a paused-toggle regression.

## Replacement film

- Local video: `/Users/rohanparmar/Desktop/videos/engram-swarm-v2/renders/engram-swarm-v2.mp4`.
  36 seconds, 1920×1080, 30fps, 1,080 H.264 frames with AAC audio;
  45,914,180 bytes. SHA-256:
  `1f17c7196c3fc65367df0fe79e1d09b40048e6a61bee00d309f62972a76c3537`.
- [Reproduction source ZIP](../campaigns/swarm-demo/evidence/concept-visual-20260918/engram-swarm-v2-reproduction-source.zip):
  180,631 bytes; 44 safe entries; CRC and 43 embedded-file hashes pass;
  SHA-256 `5b249c578fc19b1352a91b8fac53e6b2f636188b09b97968ac88bc5b9cd5d759`.
  It contains editable composition source, fonts, runtime, licenses and capture
  recipe. Regenerate footage from the pinned Engram source and download the
  licensed music; this is not a self-contained media bundle.
- HyperFrames 0.8.47 strict checks pass at 26 explicit times, including the new
  24.2s cut boundaries. A separate 26.7s check passes all four contrast checks
  after strengthening the feathered title wash over the moving warehouse door.
- The actual final encode decodes without errors. The disclosure image remains
  present in all 1,080 frames. The film agent reviews 24 encoded samples; the
  coordinator independently reviews 108 frames at 3fps across the entire cut,
  then runs uninterrupted local Chrome playback through `ended=true`, muted.
  No remaining visible finding is observed in that review. This does not imply
  per-frame physical qualification or subjective audio listening.
- Audio levels: mean −20.7dB, peak −4.4dB. Music is Scott Buckley's *Origami*,
  CC-BY 4.0, credited in the film. Preserve the credit in any upload description.
  [Film provenance](../campaigns/swarm-demo/evidence/concept-visual-20260918/film-PROVENANCE.md)
  and [validation](../campaigns/swarm-demo/evidence/concept-visual-20260918/film-VALIDATION.md)
  record sources and limits. No public publishing or feedback upload occurred.

The rebuilt interactive preview runs at `http://127.0.0.1:5192/concept.html`;
the MP4 runs at `http://127.0.0.1:5193/renders/engram-swarm-v2.mp4`.
Refresh listeners on a later session. The World Labs export remains absent and
import remains prepared. Original campaign acceptance stays incomplete.
