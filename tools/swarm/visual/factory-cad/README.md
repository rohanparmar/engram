# Editable concept factory CAD

This isolated film asset generator uses the installed native FreeCAD 1.1.3 /
Open CASCADE 7.8.1 kernel. It does not change the existing 28-part Engram Design
contract, canonical beliefs, policy, or dispatch. Its world is authored temporary
geometry, not a World Labs export. Its acceptance event has concept-only authority.

The public seam is `build_factory(output, feedback, observation, source_world)`;
the command line invokes that same seam. Run from the repository root using
FreeCAD's own bundled Python, independent of Engram's Python environment:

```sh
/Applications/FreeCAD.app/Contents/Resources/bin/python \
  -m unittest discover -s tools/swarm/visual/factory-cad -p 'test_*.py'

/Applications/FreeCAD.app/Contents/Resources/bin/python \
  tools/swarm/visual/factory-cad/factory_cad.py \
  --output /tmp/engram-factory-v1-fresh

/Applications/FreeCAD.app/Contents/Resources/bin/python \
  tools/swarm/visual/factory-cad/factory_cad.py \
  --output /tmp/engram-factory-v2-fresh \
  --feedback /path/to/feedback.json \
  --observation /path/to/observation.json \
  --source-world /path/to/source-world.json
```

Each output directory must be new. V1-only generation emits no V2. V2 requires
the structured `engram.synthetic-feedback.v1` event, exact observation bytes,
and source world bytes. Their SHA-256 values, object identity, frame, revision,
timestamp, visible samples, measured bounds, and corresponding occupied-cell
identities must agree. The source world's parsed geometry must equal this
generator's V1 plan. The sensing producer owns calibrated raycast/occlusion
validation; the CAD consumer does not reconstruct the sensor image.

Each `.FCStd` contains native `Part::Box` solids driven by an editable Parameters
spreadsheet, with separate halls, solar field, existing world, and corridor
groups. Edit spreadsheet values in millimetres and recompute to change geometry.
GeometryCheck records the **export-time** result; it is not a live check after
manual edits. To regenerate retained checks and exchange geometry, update the
source parameters and rerun the generator into a fresh directory. STEP files are
provided alongside the native documents.

World coordinates are metres, X right, Y up, Z front. CAD uses millimetres:
`(CAD X,Y,Z) = (world X,-world Z,world Y) * 1000`. JSON plans come from the same
parameters as the native solids. Corridor waypoints are axis aligned; 4 m wide
rectangular segments have square end caps. V2 changes only the corridor and
junction; the native checks cover those fused solids against the registered
footing and staging occluder. They do not establish all-site clearance, robot
trajectory safety, structural adequacy, or physical acceptance.

The retained observation covers visible first surfaces only. The full footing
solid is separately registered authored geometry, never inferred from its partial
point cloud. A successful export preserves the exact feedback, observation,
source world, checks, acceptance event, parameters, artifact hashes, and generator
hash. Formatting source JSON changes its byte hash: capture and feedback must
bind the final formatted source, or retain the original exact bytes separately.

## Native GUI replay

Open `ReplayFactory.FCMacro` in native FreeCAD and execute it through the Macro
menu. Its source constants point at the retained `cad/rendered-final-08` export
under `/Users/rohanparmar/Desktop/videos/engram-dimensional`. This consumes
`capture/acceptance-source-08`; `cad/rendered-study-04` is a preserved historical
input, not the current default. Change `ARTIFACTS` only when a newly bound capture
supersedes this packet. The macro verifies
the export manifest, opens V1, and performs an actual transactional spreadsheet
and corridor-solid revision. It recomputes native geometry and compares OCC
clearances to the retained acceptance. Capture and edit run synchronously in the
same native document; the separate retained V2 is not reopened.

The camera is orthographic, centred at world `[-14, 0, 82]`, tilted 12° from top,
with a 73 m vertical span (about 130 m across the 1920×1080 exports). Halls remain
dim context. PNGs contain the ordinary native viewport, with no editorial overlay.
Every successful run creates a fresh `cad/gui-replay-<timestamp>` directory with
V1 and edited V2 viewport images, the actual edited FCStd, and a replay receipt.
`native-progress.jsonl` records the last completed step if the application fails.
Inputs are never overwritten. The disclosure is **staged local Codex
macro in native FreeCAD**, authored temporary world, concept-only acceptance.

The edit/check seam is tested headlessly against FreeCAD/OCC. GUI execution and
visual approval are a separate root-owned check; preparing the macro does not
establish that its viewport exports have been observed. API references:
[FreeCAD native view](https://freecad.github.io/SourceDoc/d3/df7/classGui_1_1View3DInventorPy.html),
[native spreadsheet](https://freecad.github.io/SourceDoc/d0/da8/classSpreadsheet_1_1Sheet.html).

The installed `Contents/Resources/bin/freecadcmd --help` validates `-E`/`--macro-path`,
`-P`/`--python-path`, `-u`/`--user-cfg`, and `--single-instance`. A macro path flag
adds a search directory; it is not proof of macro execution. The reliable native
GUI steps for this prepared file are File → Open → `ReplayFactory.FCMacro`, then
Macro → Execute macro while its editor tab is active. A recent-file card alone
does not execute it. The native Python console can also execute the current repository macro:

```python
exec(compile(open('/Users/rohanparmar/Desktop/eg-dimensional-film/tools/swarm/visual/factory-cad/ReplayFactory.FCMacro').read(), '/Users/rohanparmar/Desktop/eg-dimensional-film/tools/swarm/visual/factory-cad/ReplayFactory.FCMacro', 'exec'))
```

The historical bounded stage02 copy avoided the stalled Desktop import path; it
does not change file permissions or TCC. Its first native V1 image succeeded at
`cad/gui-replay-20260919-011705/01-original-v1.png` under that staging directory.
The timed replay then crashed in Qt's macOS accessibility cleanup. The current
version imports Coin's SWIG types explicitly, avoids nested event pumping,
retains the active document and camera, and removes timers and repeated staging.
The synchronous native retry succeeded at 01:25 on 2026-09-19. Its retained packet
is `cad/native-replay-07` under the film delivery directory: both actual native
1920×1080 PNGs, edited FCStd, source/acceptance receipt, progress and hashes.
Independent reopening/recomputation matched accepted V2 solids and eight unchanged
halls; both images match the retained footing projection within 2.48 pixels
including native outlines. This verifies that bounded study replay, not final film
acceptance or a general fix for Qt accessibility crashes.

The current bound replay is `cad/native-replay-08`, using
`cad/rendered-final-08`. It retains actual V1 and edited V2 1920×1080 images and
the editable saved document. The packet's saved-document check reports all 103
native shapes equal to accepted V2 and its projection check passes. A subsequent
accessibility capture crashed FreeCAD after export; the completed files were
independently verified. The source observation SHA-256 is
`008c12534ad30ead71711d80a2ab39c3562b0c95da85c4d96a9dc53acb1fbf79`, with acceptance
`concept-revision-accepted-231122ec2885f959fda55c80`. The repository's formatted
V2 SHA-256 is `8fddfffe89d349c7eec011bfb98570850f15ee047377ec5cdac56479e140dcfc`;
the native export's differently formatted JSON hashes to
`9cbddb3c35ad27273e6b02ad09b15f08bedfb25f7f610fbfab7884012b408290` and has identical
parsed content. Study04/replay07 remain historical. Neither the packet name nor
this native CAD proof establishes final film, audio, editorial or root-gate
acceptance.

Do not use the macOS bundle
launcher as a CLI-help probe: this installation starts GUI initialization and
prints its environment. No installation flags or app preferences need changing.

On this machine, two attempted non-UI render paths failed: Qt `offscreen` cannot
create the OpenGL context required by `QOpenGLWidget`, and the bundled Coin
`SoOffscreenRenderer` cannot create its CGL pBuffer/pixel format. The latter also
lacks simage image output. No headless native viewport image is claimed. Probe
receipts are under `/tmp/engram-freecad-offscreen-probe/`; the GUI is the remaining
native-render path.

`cad_projection()` retains the same requested camera in native CAD millimetres
and the renderer's metre frame, plus both row-major transforms. A generated
mapping is retained as `cad/projection-study-01.json`, and new GUI replay runs
write `projection.json`. Actual viewport pixel framing still requires GUI
verification. The inspection target is an editable `inspection-bracket-01` solid
at world `[-42, 2, 67]`, size `[1.2, 0.18, 0.5]`; it is unchanged between revisions.
The renderer's initial +0.16 m X offset is an observation/correction scenario,
not a change to the accepted CAD target.
