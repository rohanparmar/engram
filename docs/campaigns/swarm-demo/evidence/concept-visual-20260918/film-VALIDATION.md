# V2 final film validation — 2026-09-18

Final artifact: `renders/engram-swarm-v2.mp4`.

- 1920×1080, 30fps, 36.000 seconds, 1080 H.264 video frames, AAC stereo audio.
- 45,914,180 bytes.
- SHA-256: `1f17c7196c3fc65367df0fe79e1d09b40048e6a61bee00d309f62972a76c3537`.
- Film-source revision: `fabe4aaa3c0a5c8d5b061a9e3a0dda334b70921c`.
- Raw source SHA-256: `9b21210e8d3d0e594fc0b74a81bed635f4266c3ed3747ceae496f905fdde878c`.

## Observed checks

HyperFrames 0.8.47 `check --strict --snapshots` passed with zero errors and zero
warnings across lint, runtime, layout, motion and contrast. The layout sweep
used these **26 explicit sample times**, including both sides of scene cuts and
the internal camera cut at 24.2 seconds:

`0,0.4,1.5,2.95,3.05,3.5,6,8.95,9.05,12,14.95,15.05,19,22.95,23.05,24.15,24.25,25.5,26.7,27.95,28.05,30,31.95,32.05,34,35.95`

This was not automatic transition-boundary discovery. The root motion sidecar
checked the persistent disclosure over 300 seeks. The seven subcomposition
sidecars are available for individual scene checks; they were not separately
reported as executed by the root check. Contrast passed all 24 checks across
five sampled times. Exact output: `validation/check-final.json`.
A separate final check at 26.7 seconds passed all four contrast checks and
reported no error or warning (`validation/check-adapt-26.7.json`). This directly
checks the dark garage-door background that prompted the final title-wash fix.

The render used two workers, delivery quality, hardware browser GPU and 30fps.
It completed in 41.7 seconds. Exact receipt: `validation/render.log`.

`python3 verify-output.py` independently checked the **actual encoded MP4**:

- FFmpeg decoded the complete file with no errors.
- Metadata confirms the dimensions, 36-second video duration and 1080 frames.
- The `SCRIPTED CONCEPT` region matched the visually reviewed first-frame
  crop in all 1080 frames. Maximum mean absolute RGB difference was
  1.145, under the threshold of 3. This is an image-persistence check, not OCR.
- 24 encoded frames spanning all seven shots and both sides of cuts were
  extracted and visually reviewed in `validation/encoded-contact-sheet.jpg`.
  No black scene, previous-scene title leak, clipped title or missing CAD
  illustration was observed in those samples. The detour tracking shot keeps
  C1 visible; the illustrative CAD and joint-lift action remain readable.
- Audio is present. FFmpeg measured mean −20.7dB and peak −4.4dB, with no
  clipping indicated. A subjective listening assessment is not claimed.

Earlier preview MP4s and their receipts remain in the complete local project;
they are excluded from the lean source archive. Parent review found stock-carrier
and barrier-return intersections in the first preview's source world. The final
source revision corrects those paths and adds the tracking cut for a readable
detour. The delivered capture uses that corrected source.

The title wash was adjusted after initial still review to remove a hard lower
edge. A stronger localized feathered wash was then added to the adapt shot to
keep both title lines readable as a dark garage door passes behind them. The
actual encoded 26.7-second frame was visually checked after the final render. Older `snapshots/hero` images precede that change and the corrected source
capture; use the encoded contact sheet for the delivered appearance.

Studio is running at `http://localhost:3018/#project/engram-swarm-v2`; its server
returned HTTP 200 during handoff. Local preview availability is time-sensitive.

## Reproduction source

The lean archive excludes MP4s, isolated music, screenshots and the validation
folder. Receipt paths in this report refer to the complete local project or the
repository evidence packet, not embedded ZIP files. Its direct
Playwright wrapper was smoke-tested for frames 0–1 using separate headless
Chrome 153.0.8010.50. It produced two 1920×1080 JPEGs with no page exception;
receipt: `validation/reproduction-smoke.json`. The copied `captureFilm` helper
was byte-compared with the helper at the exact final source revision.

The full source capture used the parent agent's Playwright CLI workflow in
120-frame chunks. A full 1080-frame run of the archive's direct wrapper and a
clean Engram dependency install are not claimed. `REPRODUCTION.md` distinguishes
those paths and records the exact repository toolchain and encode commands.

`build-source-archive.py` uses an explicit file allowlist, fixed ZIP timestamps,
per-entry SHA-256, safe relative paths and CRC verification, and rejects an
archive at or above 5,000,000 bytes. The final archive receipt is stored beside
the archive in `reproduction/source-archive-receipt.json`.

## Boundaries

These checks validate presentation construction and encoded media, not LIVE
robot operation, physics, task-graph acceptance or production readiness. The
CAD tool flow is explicitly illustrative. The World Labs environment remains
undownloaded; the film says world import is prepared. The previous video
project was not modified. No publishing, public project upload or external
feedback submission occurred.
