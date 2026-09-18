# SW-32 dimensional film — WIP checkpoint

## Bounded objective and status

The user requested a new 90-second concept film and a separately edited
30-second cut: one eight-hall factory, a solar field, 2,048 distinct authored
robot instances, and an observation → actual CAD revision → affected
construction loop. The current direction uses native DaVinci Resolve finishing,
no editorial captions or narration, and retained source media. The user deferred
the unavailable generated-world asset and approved mark. This checkpoint uses
an authored site and a final world hold; neither is represented as the missing
World Labs environment or an approved logo.

This is a user-assigned bounded presentation objective on
`task/SW-32-dimensional-film`, based on
`5ade4bdd4a89726831367087e7d30d36b8c92c7d`. It is **WIP**, not canonical SW-32
acceptance. No LIVE dispatch, model session, policy approval, physical test,
structural qualification, or 2,048 independent autonomous sessions is claimed.
The original campaign and earlier film projects remain preserved.

## Implemented source

- Separate `factory.html` deterministic 90-second scene and 12-second causal-loop
  study, with physical, calibrated synthetic depth, registered first-surface
  points, observed occupancy and CAD representations of the same site.
- A 2,048-ID registry reserves eight hero IDs and renders 2,040 instanced
  background machines. Mixed hall crews work around shared supported parts;
  background work continues during the local revision. This is authored
  choreography and sampled geometry checks, not a fleet controller or physics.
- Real FreeCAD/OCC V1/V2 documents, STEP exports, parameters and static geometry
  checks. Retained local `cad/rendered-study-01` checks show V1 overlap
  approximately 10.24 m³, V2 zero overlap and 2.5 m minimum clearance against
  the registered footing and staging occluder, with a 2 m requirement. This is
  a scoped static check, not all-site or trajectory acceptance.
- Feedback binds exact synthetic observation bytes and the same footing ID;
  only the corridor/junction revision changes. The concept revision event is
  explicitly authored-only. Revised construction uses fixed carried pieces,
  and inspection measures sampled residual against intended CAD geometry.
- Editable FCPXML timelines for 90 seconds, 30 seconds and the 12-second study,
  plus separate licensed-score/effects stems. The 30-second edit retains the
  entire source 40–61s discovery-to-rebuild sequence at source speed. Real native
  CAD viewport stills are supported only when supplied; none is invented.

## Observed evidence and unfinished delivery

Local project: `/Users/rohanparmar/Desktop/videos/engram-dimensional/`.
The 12-second source ProRes movie has 360 frames at 1920×1080/30fps. The full
master source capture is in progress. Final native Resolve 90-second and
30-second graded exports, a final DRP, complete playback review and subjective
audio listening are **not yet done**.

Native Resolve 21.1 menu scripting created the intended project, then its first
import attempt failed because restricted Lua lacks `io`. The helper now embeds
Python-checked readiness flags, has no native filesystem calls, and has an
isolated regression test with `io=nil`. Actual native import after that fix is
pending at this report's initial checkpoint. Script compilation and stubbed API
tests do not establish an imported or rendered timeline.

Three FCPXML files pass the Apple 1.7 DTD. Nine stereo 48 kHz WAVs have exact
sample counts and recorded hashes. Premix measurements: master −20.28 LUFS /
−4.28 dBTP, cut −21.09 / −6.67, study −22.80 / −10.26. These are numerical
measurements, not an audition. The local editorial manifest and validation
receipt retain missing-media and native-import status explicitly.

The pinned-toolchain rerun passes all 31 factory TypeScript tests (0.890880 s
command time) and six editorial Python/restricted-Lua tests (0.090523 s). The
Lua regression uses isolated stub APIs and does not invoke Resolve. All 14
retained CAD packet artifacts match their recorded lengths and SHA-256 hashes.
Exact root-gate results and log paths follow below.

### Root gates at this WIP checkpoint

Commands ran on 19 September local time with the shared pinned mise/tool cache,
Python environment and lockfiles. This is a dirty WIP checkout, not a frozen
final-source qualification. All command output and source/plan hashes are retained
under `/Users/rohanparmar/Desktop/videos/engram-dimensional/validation/root-gates/`.

| Check                      | Observed result                                                                         | Receipt                  |
| -------------------------- | --------------------------------------------------------------------------------------- | ------------------------ |
| Factory TypeScript tests   | PASS, 31/31, 0.890880 s                                                                 | `factory-typescript.log` |
| Editorial Python/Lua tests | PASS, 6/6, 0.090523 s                                                                   | `factory-edit.log`       |
| `just fmt`, initial        | Exit 127, 3.793770 s: `clang-format` absent from PATH                                   | `fmt.log`                |
| `just fmt`, corrected PATH | Exit 1, 5.216326 s: pnpm refused to purge shared linked modules without a TTY           | `fmt-retry.log`          |
| `just lint`                | Exit 1, 68.677683 s: preserved oversized ZIP rejected by secret scanner                 | `lint.log`               |
| `just test`                | Exit 1, 78.463626 s: same ZIP preempted the license-policy fixture's expected rejection | `test.log`               |

The format retry used the locked `clang-format 23.1.0` from the shared `.venv`.
It reached `scripts/ci_format.py`, whose explicit frozen pnpm install has no
supported skip-install mode. pnpm returned
`ERR_PNPM_ABORTED_REMOVE_MODULES_DIR_NO_TTY`. Shared dependency symlinks were
preserved; no purge, formatter bypass or policy change was made. Formatting is
therefore **not passed**. The recorded factory TypeScript and CAD plan hashes
are unchanged across both attempts.

The lint/test failure is the existing
`docs/campaigns/swarm-demo/evidence/concept-film-source-20260918.zip`,
10,544,071 bytes versus the scanner's 5,242,880-byte limit. Its SHA-256 is
`1a4bbf6751e8883af6090bbf869354ea42f31ccca8cd0738311ff1a6e4589bed`;
Git blob `3433409e919c445825da65a9673393ec7416dacd` matches this checkpoint's
base `HEAD`. The archive and scanner remain unchanged. Root test stops in
`test_disallowed_license_branch_reaches_real_policy_gate`; later root commands
are **NOT_RUN**, not passed. `summary.json` and `baseline-archive.json` retain
exact commands, timings, environment paths and identity checks.

The additional docs-links check passes repository-aware links, generated
references and broken-link/anchor self-tests, then strict MkDocs exits 1 in
3.192337 s on three existing links in unchanged `concept-demo.md` and the
prior visual-rebuild report. An initially copied out-of-doc-tree link in this
new report was corrected before that retry. The remaining warnings are not
introduced here; `docs-links.log` and `docs-links-retry.log` retain both runs.
The new report passes Prettier and `git diff --check`.

## Compatibility, safety and provenance

The new film entry and local tooling do not change EMP, API, database, model,
authorization, retention or original CAD acceptance contracts. Removing the new
film entry/tools is the rollback. Sensor poses are authored ground truth;
first-surface depth and map evidence are synthetic. No SLAM or physical sensor
qualification is implied.

Existing pinned robot/site assets retain the licenses and provenance recorded in
`ui/swarm/public/assets/concept/PROVENANCE.md`.
New fleet geometry and choreography are original authored assets. Dimensional
material is research reference, not Engram footage. Local mechanical Foley is
CC0 BMacZero/jwiese; wheel rumble is disclosed original synthesis. The score is
CC BY 4.0 and requires this delivery/publication credit outside the no-text film:

> 'Origami' by Scott Buckley - released under CC-BY 4.0. www.scottbuckley.com.au

Audio source URLs, licenses and hashes are in local
`source/audio-provenance/audio-assets.json`; cue and mix identities are in
`source/editorial/audio-mix.json`. No paid calls, account changes or publication
were performed by the editorial tooling. Source is not yet frozen/reviewed for
final delivery; DCO sign-off is required for any resulting commit.

## Fleet visual polish checkpoint

The follow-up fleet slice preserves exactly 2,048 unique robot records (eight
reserved heroes and 2,040 instanced background machines). Eight hall interiors
now contain 640 workers in small mixed-role groups with nine-metre central
logistics aisles. The remaining crews occupy separated fabrication, solar and
service work areas. Shared frame, duct, solar and service-module workpieces use
matched support rigs and distinct task heights, periods and material-feeder
approach/dwell/retract motion. This is authored concept choreography.

All five fleet tests pass, including conservative chassis bounds at 364 sampled
times across 0–90 seconds, hall wall/column and protected hero-area clearance,
site-floor bounds, continued work during the local revision, and byte-identical
seek replay. Application TypeScript and scoped Prettier checks pass. Exact
commands, timings and fleet source/test hashes are retained locally under
`/Users/rohanparmar/Desktop/videos/engram-dimensional/validation/fleet-polish-08/`.
These samples are not continuous physics qualification or exhaustive checks of
all attachments against every world prop.

Six 1920×1080 headless artifact frames at 26, 29, 53, 58, 73 and 86 seconds
completed with no page errors and were visually inspected. Local
`capture/fleet-polish-08/before-after.png` compares the prior full06 fleet at
left with this slice at right, at 26 and 73 seconds. The new central aisles and
shared task groups are readable in those stills. Full encoded-film motion and
final master/cut delivery remain outside this fleet checkpoint. The root gate
limitations above remain unchanged; this narrow validation does not supersede
them.

## Native Resolve compatibility follow-up

The root agent subsequently completed a native study import/render using the
user-owned Movies mirror, after Desktop-based import stalled. Independent
FFprobe of
`/Users/rohanparmar/Movies/EngramDimensionalEdit07/ENGRAM-study12-native-07_V1-0001.mp4`
confirms H.264 at 1920×1080, 30 fps and 360 video frames, plus AAC audio. The video
stream is exactly 12 seconds; AAC encoder padding extends the audio stream to
12.074667 seconds. This is a study export, not the final master or cut.

A native property probe rejected the optional
`ReplaceExistingFilesInPlace=false`. The helper now omits that field and retains
unique filenames. A regression executing the actual template against restricted
stub APIs failed before removal and passes afterward; all six editorial tests
pass. It verifies queue ownership as well as the earlier `io=nil` behavior.
The root's native codec discovery found MOV/ProRes 422 HQ + LPCM and MP4/H.264 +
AAC; the helper's separate `AudioBitDepth=24` field remains unprobed. No claim is
made that every documented render property is supported. The recipe now uses a
Movies media mirror and regenerated absolute media URLs without changing API or
application security settings. Local receipts are under
`validation/resolve-compatibility-07/`. No audition or final master/cut export is
claimed by this update.
