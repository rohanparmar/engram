# SW-32 companion concept film — 18 September 2026

## Bounded objective and result

The user additionally requested a video in the style of
<https://x.com/donaldjewkes/status/2100649191517351986>. That post quotes the
Exa Snapshot launch. The film adapts its short opening, camera flight through
cards, and restrained brand close using original Engram concept recordings.
No reference footage, presenter, logos, or soundtrack is redistributed.

The local deliverable is a 24-second 1920 × 1080 H.264 MP4, 30 fps, with stereo
AAC audio. It shows CAD geometry, robot coordination, an operator-triggered
lane block and detour, and the completed concept workcell. CONCEPT SIMULATION
remains visible throughout. World import is prepared; no World Labs environment
is depicted. This user-assigned presentation objective does not complete the
original SW-32 campaign or any canonical/physical acceptance task.

## Artifacts and reproduction

- MP4: `/Users/rohanparmar/Desktop/videos/engram-swarm/renders/engram-concept.mp4`
- Local editable project: `/Users/rohanparmar/Desktop/videos/engram-swarm`
- Studio: `http://localhost:3017/#project/engram-swarm` while its server is running.
- [Portable editable source](../campaigns/swarm-demo/evidence/concept-film-source-20260918.zip)
  includes four scenes, actual app clips, local font/GSAP, original generated
  score, provenance, and machine-readable validation receipts. Extract and read
  its README. HyperFrames 0.8.47 is pinned; a first CLI install needs network.
- [Contact sheet from the encoded MP4](../campaigns/swarm-demo/evidence/concept-film-contact-sheet-20260918.jpg).
- Source ZIP SHA-256:
  `ae3557db09927cc020f8864bf53113a826555725da049c32fc1579651aab7223`.
- MP4 SHA-256:
  `7af27718c20e647b27023f267bb14d74079728864d9d2f4bafeeffe6fbfe3476`.

App source was frozen at `3af93b5d` and merged in PR291/main `26d73380`.
All footage uses the app's original grid environment. Native control actions,
clip hashes, frame counts and capture provenance are retained in the archive.
Inter's OFL license and GSAP's copyright/license reference are included. Music
is original deterministic synthesis; the whoosh is the recorded HyperFrames
bundled effect. No voice generation or hosted rendering was used.

## Observed verification

- HyperFrames lint/runtime/layout/contrast checks pass with zero errors or
  warnings, using 15 explicit sample times.
- The optional motion analyzer was not enabled. Decoding proves 105/105 unique
  plan frames, 270/270 coordination frames and 225/225 adaptation frames; the
  close intentionally holds its brand card.
- MP4 probe: 24.000 seconds, 720 frames, 1920 × 1080, 30 fps; AAC stereo 48 kHz,
  24.000 seconds. File size 15,348,509 bytes. Archive integrity passes.
- Concept badge region verified across all 720 decoded frames, 793–801 lime
  pixels each. The final encoded 18s/23.5s frames retain the badge even though
  some diagnostic contrast screenshots transiently omitted it.
- Audio analysis: peak −12.5 dBFS, mean −28.7 dBFS, no clipping. Not subjectively
  auditioned through an audio device.
- Independent visual/claim reviews corrected cross-scene visibility leaks and
  premature incident wording. Three rotated card labels have narrow intentional
  overlap annotations after visual inspection; no global layout suppression.
- Local four-worker render completed in 22.2 seconds on the Apple M5 Max.
- Repository CI format check, documentation link/reference self-tests and strict
  MkDocs build pass. Initial bare-shell checks lacked Cargo/MkDocs; the final
  commands passed with the existing pinned toolchain and docs dependency group.

No app/runtime source changed after PR291. The root suite was not repeated for
this isolated presentation archive; sandbox formatting/lint/build/viewer checks
passed, while the full root test and scope guard retain the reproduced Homewalk
baseline failures documented in
[the sandbox report](SW-32-concept-sandbox-20260918.md). This checkpoint provides
presentation artifacts, not new LIVE/model/physical evidence or authorization.
