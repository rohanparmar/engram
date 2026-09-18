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

## Standards review: current CAD provenance correction

The fixed `5ade4bdd...c9d8ac75` Standards review found that TASK-NOTE and the
default native macro still identified historical study04 while the committed
renderer used final08. The note, CAD README and macro now identify
`cad/rendered-final-08`, `capture/acceptance-source-08` and actual
`cad/native-replay-08`. Study04/replay07 remain explicitly historical, with
their earlier identities and failures preserved. No CAD geometry changed.

The read-only verification in `/tmp/engram-factory-provenance-current-08.json`
passes all 14 source-packet and 13 native-replay artifact hashes/lengths, exact
V1 source bytes, observation/acceptance binding, macro syntax/default routing,
and native-export versus formatted-renderer V2 parsed equality. The current
formatted V2 digest is
`8fddfffe89d349c7eec011bfb98570850f15ee047377ec5cdac56479e140dcfc`; its differing
native JSON digest is documented rather than treated as a byte match. This
resolves the provenance correction only. No new GUI replay, root gate, final
editorial export, listening review or final film acceptance is claimed.

## Final-10 implementation checks and review closures

The required gates ran sequentially on `c9d8ac75` plus the frozen 14-file
working-tree delta. Every tracked file remained byte-identical throughout all
three commands, with aggregate SHA-256
`dc3c5536ac2cd2bb492b87fcb19a31c8c9a124f094adc4aa4c126d7210c94acb`.
Both shared dependency symlinks and both CAD plan hashes were preserved. Exact
commands, pinned environment, before/after file hashes and logs are retained in
local `validation/root-gates-final-10/` beneath the dimensional film project.

| Required command | Exit |     Elapsed | Observed result                                                                                  |
| ---------------- | ---: | ----------: | ------------------------------------------------------------------------------------------------ |
| `just fmt`       |    1 |  5.922724 s | pnpm `ERR_PNPM_ABORTED_REMOVE_MODULES_DIR_NO_TTY`                                                |
| `just lint`      |    1 | 28.714793 s | Existing source ZIP exceeds the scanner's 5,242,880-byte cap                                     |
| `just test`      |    1 | 74.022094 s | The same ZIP rejection intercepts the disallowed-license fixture before its expected policy gate |

The 10,544,071-byte ZIP retains Git blob
`3433409e919c445825da65a9673393ec7416dacd` at both `5ade4bdd` and `c9d8ac75`.
No archive, scanner policy or shared dependencies were changed; no `CI=true`
override was used. Root gates are not green, and commands after the recorded
failures are NOT_RUN. This append and the ledger update follow the gates and
receive separate scoped formatting and whitespace checks.

The retained root run in `validation/factory-tests-final-10.log` passes all 42
factory TypeScript tests. The actual Resolve probe additionally accepted
`AudioBitDepth=24` and `UseUniqueFilenames=true`, but rejected
`UniqueFilenameStyle=1`; this supersedes the earlier unprobed-bit-depth note.
The helper omits the rejected property. Its restricted-API regression failed
before removal and all six editorial tests passed afterward; Ruff lint and
format checks pass. Receipts are in `validation/resolve-unique-filename-style/`.
These property and stub results do not establish a completed final render.

The fixed `5ade4bdd...c9d8ac75` Spec review found unsupported service-load
custody on approach, carrier overlap during exchange, and missing corridor
as-built measurement against V2. The service transfer now preserves support
and withdraws a further 0.4 metres before turning. Eight state tests pass;
2,201 sampled part/jig poses and 11 fresh stills cover that bounded exchange
(`validation/service-review-02/`). The corridor now retains an actual 81-second
synthetic first-surface observation against CAD-only V2 geometry, with measured
residuals, coverage, frame/hash provenance and a sparse 81–82-second overlay.
Seven inspection tests and 27 combined sensing/inspection/corridor tests pass,
including offset, unmatched-return and fully occluded cases
(`validation/corridor-inspection-02/`). These close the three recorded Spec
findings within their stated scope; they do not qualify unseen surfaces,
continuous physics or a physical site.

The Standards finding about stale current CAD provenance is closed by the
27-artifact verification above. The Spec reviewer contributed subsequent fixes
and tests, and neither reviewer claims an independent review of every final
14-file delta. Their bounded closure evidence is retained rather than presented
as a new independent whole-tree approval.

Native CAD replay08 retained both 1920×1080 V1/V2 images, the actually edited
FCStd and completed receipt; the application then crashed during the subsequent
accessibility query. The saved model recomputes against accepted final08
geometry. This establishes the retained artifacts, not stable GUI operation.
The final native 90-second master, 30-second cut, encoded-film acceptance and
listening review remain pending at this checkpoint. The world remains authored
temporary geometry; the user-supplied World Labs world and approved mark remain
deferred. No LIVE or physical campaign acceptance advances.

## Native final timeline and export checkpoint

The native Resolve project `Engram Dimensional Final 10` now contains the
360-frame study, 2,700-frame master and 900-frame cut. Each has one picture track
and two audio tracks. All three ProRes 422 HQ / 24-bit stereo PCM exports
completed through the actual local application. The 90-second master probes at
1920×1080, 30 fps, exactly 2,700 frames and 90 seconds of 48 kHz stereo audio.
The source ProRes encoder emitted packet-allocation warnings; independent full
source decoding with `-xerror` passes. The warning log is retained.

The three native H.264/AAC jobs also report Complete/100 percent: study
`2cef7adc-6918-436c-872c-238c5c9c648d` (1,817 ms), master
`d9dc3ef4-b0b5-409b-a297-661eac4fe052` (7,010 ms), cut
`e5a09506-16aa-4446-8868-2802acd3c576` (2,864 ms). The actual project was saved
and exported to
`/Users/rohanparmar/Movies/EngramDimensionalFinal10/resolve/Engram-Dimensional-Final10-with-exports.drp`.
Media and interchange are retained in the same Movies project; a local delivery
copy is under `Desktop/videos/engram-dimensional/delivery-10`. Earlier native
trial project 07 and source studies remain preserved.

The revised study passes full AV decoding and a sampled visual review including
its 480-pixel muted preview. Full master/cut encoded review is in progress at
this source checkpoint. Native CAD inserts are held real viewport captures, not
a recording of interactive typing. No uninterrupted human-equivalent playback
or subjective soundtrack audition is claimed. The World Labs environment and
approved mark remain user-deferred. These exports do not close canonical SW-32,
LIVE execution, or the root-gate limitations above.

## Delivery review and final source review

The exported 90-second and 30-second native ProRes files now pass full picture
and audio decoding, exact frame-count checks and black-interval detection.
The native H.264 copies also independently decode without errors. Their SHA-256
identities are `88a2cb7732f2b6ab39b7925a718bbe18ab8d8efec2ef46bdb0b97507b4d74769`
(master) and `7fdb8d242c59be33ea3b44c64e71481a463d4fe22fdd3305fb826502e3afd2c6`
(cut). Muted 480×270 previews, a cover frame, native project, editable CAD,
render inputs, registry, timecode mapping and source archive are retained in
`/Users/rohanparmar/Desktop/videos/engram-dimensional/delivery-10/`.

Encoded review inspected twelve whole-film/dense-sequence contact sheets and
nine full-resolution stills, including the matched CAD-to-world boundary,
supported service transfer, battery handling and geometric inspection. No
material export blocker was observed in these samples. Fine CAD/inspection
marks are subdued at phone width. This is sampled temporal visual review and
full decoding, not uninterrupted human viewing or subjective audio listening.
The native full timeline was also played and visually sampled in Resolve.
The exact packet is `validation/native-final-10/`, whose receipt SHA-256 is
`beef8d337225445c76f1875504acbb1c970b6b002e0f8e24165c792b4f499686`.

Separate read-only Standards and Spec reviewers examined the fixed final
implementation delta `c9d8ac75...d80daaf25977e234bfe0acaa56d021ca8c3eb329`.
Both report zero new material findings; all twelve Standards heuristics were
considered. This closes the bounded source review, not the explicitly failed
root gates, final artistic approval, subjective listening, user-deferred World
Labs/mark delivery, or canonical/LIVE campaign acceptance.

## Service wheel correction and industrial base revision — Final 11

The user reported the robot at 1:07 moving perpendicular to its wheels, then
requested a World Labs generation prompt and better robot models with a
Higgsfield Seedance 2.5 realism experiment. This is a bounded film revision,
not a robot-controller or canonical campaign acceptance change. The branch is
`task/SW-32-service-wheel-fix`, based on merged `ba0ead5099f632b3a86fdf987a15e3fec66e59a3`.

An actual renderer regression reproduced 1.2996 m/s of sideways chassis motion
at 67 seconds with fixed wheel axes. The battery service now finishes each
longitudinal movement, turns while stationary, and drives along its wheel
planes. The arm target is transformed from the shared battery position into
the rotated robot frame. Signed wheel travel includes opposed wheel rotation
while turning. A slower empty return replaces the former 2.4 m / 0.4 s crossing.
Batteries lift clear of charger guides; fork channels provide receiving support
in both charging positions and the carrier tray. The carrier departs with the
installed spare. Foley and motor cues follow the revised custody times.

The service hero uses detailed Clearpath Husky A300 manufacturer visual meshes,
pinned to `726d7fba367f18e53899d3ac03f0b276380ae847`, with retained BSD-3-Clause
license, source hashes and a reproducible conversion. A uniform visual adaptation
fits the film's 0.18 m tire radius and an authored mounting block supports the
existing articulated UR5e. This combination is an authored concept variant;
it is not a manufacturer-approved configuration, payload claim or endorsement.
The other robot rigs and the 2,048-instance registry remain retained.

The source GLB is 5,040,966 compressed bytes. Its SHA-256 is
`5560978db77cbb02fc8ae433d2576ff711542c7371c7369efafe1d1aa05311bb`.
The asset roundtrip verifies four root-local wheel pivots, identity orientation,
rolling about X and visual ground contact. Native source dimensions, numerical
compression adaptations and runtime validation are recorded beside the asset
in `ui/swarm/public/assets/concept/robots/husky-a300-PROVENANCE.md`.

The source motion regression and sampled renderer checks are retained locally
under `Desktop/videos/engram-dimensional/validation/service-motion-11/`.
The 65–72 s probe samples 421 poses, including chassis/wheel alignment, signed
rolling, carried tool/battery position and receiving support clearance. These
are geometric presentation checks, not contact dynamics or hardware evidence.
The 44 factory tests and six editorial tests passed before final export.
Required root gates and final encoded review are pending in this append.

World Labs should generate the static empty terrain, with ridge and entrance
landmarks; editable halls, solar modules, robots and the discovered footing
remain separate registered assets. The copy-ready prompt and dated primary-source
research are in the local `delivery-11/prompts/` folder. No generated-world asset
or approved Engram mark has been supplied yet.

The actual Chrome UI lists Seedance 2.5 and accepts a reconstruction prompt, but
Higgsfield is signed out. No generation, account creation, purchase, or publishing
has occurred. The prepared pilot is a physical-only 65–72 s shot; any later
model output must be checked against the source for wheel direction, support,
identity and geometry before incorporation. Such output is generative concept
imagery, not editable CAD, a rigged 3D model or execution evidence. The prior
Resolve project and delivery remain preserved; Final 11 is a separate native
project cloned from the saved Final 10 edit.

### Final 11 required verification

The frozen source passed all 45 factory tests, six editorial tests, TypeScript,
scoped Prettier and `git diff --check`; no narrow check was skipped. Required
root commands ran in order: `just fmt` exited 1 in 6.060755 s at the existing
pnpm `ERR_PNPM_ABORTED_REMOVE_MODULES_DIR_NO_TTY` guard; `just lint` exited 1 in
31.382106 s at the unchanged oversized source ZIP; `just test` exited 1 in
79.099129 s because that ZIP preempted the denied-license fixture's expected
policy diagnostic. Later root recipe commands are NOT_RUN. The earlier
baseline ZIP identity and scanner limit remain unchanged; no bypass or dependency
purge was used. These root gates remain failed.

All tracked bytes and both dependency symlinks were unchanged across the gates.
The tracked-tree digest is
`ce4fc1e9113aa389420ee4cba0bc3cd7fcedfe5538c2adb1f0d224506fb9fcee`.
Exact commands, logs, hashes and timings are retained in
`validation/root-gates-final-11/` under the local dimensional film folder.
This verification append follows the frozen checks and receives scoped formatting
and whitespace validation separately.

The final service probe includes both charging receivers and the carrier tray:
zero sampled fork penetration, maximum chassis lateral speed 4.01e-16 m/s,
maximum S1 speed 2.1816 m/s and maximum carried tool-to-battery residual 3.63 mm.
This is sampled authored geometry, not physical acceptance. Both synthetic
observation files, inspection data, feedback, registry and CAD source hashes are
byte-identical to Final 10 in the new capture. The isolated asset color fix also
preserves geometry bytes: GLTFLoader had enabled retained blue vertex colors;
the loader disables them for the authored ivory enamel only.

The user has now signed into Higgsfield and explicitly requested its MCP. The
connection and bounded realism experiment are in progress; no generated output
has yet been accepted or inserted into the film.

### Final 11 native delivery and realism pilot

The corrected source at `ed4c0f6193056184ad13b34f9fb32a8fd41e352f`
was captured for all 2,700 master frames and a fresh 360-frame study. Native
Resolve 21.1 loaded the separate `Engram Dimensional Final 11` clone, replaced
all ten intended picture/audio sources, and retained the existing timelines,
CAD inserts and edit. All six native jobs completed at 100%: 90s, 30s and 12s
in ProRes 422 HQ/PCM and H.264/AAC. The previous Final 10 edit and media remain
preserved. Native job IDs/timings and the editable DRP are retained in the local
`Desktop/videos/engram-dimensional/delivery-11/` package.

Both fixed-delta reviews (`ba0ead50...ed4c0f61`) reported no new material source
findings. The independent Spec reviewer also reran 11 state/asset tests, all
passing. These reviews do not waive the failed root gates above. The new physical
scene is still an authored concept, with synthetic observations and known poses;
the deferred World Labs terrain and approved Engram mark have not been invented.

The signed-in account was connected to the genuine Higgsfield MCP endpoint using
normal OAuth/PKCE. Authenticated tool discovery, media upload/confirmation and a
cost-only generation request preceded one Seedance 2.5 video-edit submission:
job `4165f608-f16c-49a3-b28e-d48af5ab0fca`, corrected 65–72s reference, 1080p,
high bitrate, no generated audio, count one, quoted cost 84 existing credits.
This is the user-requested bounded experiment; no purchase or publishing occurred.
Credentials remain outside the repository and delivery. A generated result is
not a rigged 3D model, CAD artifact or execution evidence, and requires its own
motion/identity review before editorial incorporation.

All six native exports passed full audio/video decoding and exact video-frame
checks (2,700/900/360 at 1920×1080, 30 fps). Three muted 480-pixel previews and
the corrected seven-second service excerpt also decode. Native AAC tails extend
container duration by under 0.1s; ProRes PCM durations are exact. No black intervals
were detected. Encoded temporal review covers the service sequence at 2 fps,
the causal sequence at 1 fps, and the full master/cut at wider intervals. It shows
the chassis turning before translation and the retained pack/receiver identities.
The CAD bypass and changed set-out remain legible at phone width; the distant
initial observation and fine sensing marks are weaker. This is partial small-screen
acceptance, not uninterrupted human-equivalent viewing. Subjective audio listening
and full artistic approval remain unperformed.

The Seedance pilot completed, downloaded and fully decoded. Actual output is
161 frames of 1080p HEVC at 24 fps, lasting 6.708333s despite the seven-second
source. SHA-256 is
`603c987ca793c9ada76218f1b145f3edeabdc83ec486deb517b6c4c37b4feccc`.
The account balance changed from 1,800 to 1,716 credits, confirming the quoted
84-credit spend. Surface finish improves in the reviewed samples, but battery-top
and body details change and frame correspondence is not preserved. It remains a
separate appearance experiment, **not adopted into the main film**. The original
output, exact MCP request/receipts and a diagnostic side-by-side comparison are
retained under `delivery-11/higgsfield/`. Only the comparison normalizes its right
pane to seven seconds/30 fps; the provider output remains untouched. No second
generation or 3D model job was submitted.
