# Factory CAD slice — 2026-09-19

The current editable native V1/V2 artifacts are `cad/rendered-final-08`, under
`/Users/rohanparmar/Desktop/videos/engram-dimensional`. They consume the exact
full-scene `capture/acceptance-source-08` observation and feedback. The renderer's
V2 plan is the formatted accepted export. This binding is concept-only; the
`final-08` packet name does not establish final film or root-gate acceptance.

This is an isolated concept-film asset, leaving the existing 28-part Design and
live campaign configuration unchanged. The user approved temporary authored world
work while the World Labs export and approved brand mark are pending. Native CAD
and its acceptance are local and concept-only, not physical or policy authority.

Eight halls, 80 solar tables, the existing footing, staging occluder, ground,
inspection target, corridor, junction, and yard locations share the renderer's
metre frame. Native FreeCAD solids use the documented millimetre mapping. The
`inspection` target is an editable plate centred at `[-42,2,67]`, with size
`[1.2,0.18,0.5]`, unchanged between V1 and V2. Its initial +0.16 m X offset belongs
to the renderer's inspection scenario, not the accepted CAD target.

OCC measures V1 footing overlap 5.76 m³ and staging overlap 4.48 m³. V2 changes
only the corridor and junction, with its approved left bend at −31 m. V2 has
zero overlap, footing clearance 7 m, and staging clearance 2.5 m against a 2 m
requirement. The inspection plate's native centre/dimensions also pass. The
checks cover those registered solids, not all-site clearance or robot physics.

Current retained bindings:

- V1 source SHA-256: `9e070da2d47228ff0529345eaf3dafc66e0ca903501630c14a07c17a43fad74b`.
- Observation SHA-256: `008c12534ad30ead71711d80a2ab39c3562b0c95da85c4d96a9dc53acb1fbf79`.
- Acceptance event: `concept-revision-accepted-231122ec2885f959fda55c80`.
- Formatted renderer V2 SHA-256: `8fddfffe89d349c7eec011bfb98570850f15ee047377ec5cdac56479e140dcfc`.
- Native export V2 JSON SHA-256: `9cbddb3c35ad27273e6b02ad09b15f08bedfb25f7f610fbfab7884012b408290`; its parsed content equals the formatted renderer plan.
- Early observation: zero footing returns; discovery: 1,227 footing returns.

The earlier `cad/provisional-revision` three-solid capture, `rendered-study-01`,
`cad/rendered-study-04` / `capture/look-04`, and temporary V2 bootstrap plan are
historical. Their original artifacts remain intact. Study04 bound observation
`5d44ba9e5dffcbd811c7fcd94c737a17b752ad855a5b6c9294a07891e9f4b22a`,
acceptance `concept-revision-accepted-ff3a88312a3aa9ebd2594155`, and formatted V2
`cfcc7020e7040f49b9896a3124e453588999e24b008e1c6c22755b332cc79674`.
Those identities do not describe the current renderer plan. New rendered-scene
geometry or observations require fresh bound acceptance evidence.

Six native-kernel tests pass: V1 conflict/no premature V2; bound feedback and
editable spreadsheet recomputation; eight inconsistent event cases rejected
before export; a changed world rejected despite a matching replacement hash;
an actual native V1-to-V2 edit; and the CAD/renderer coordinate transform. They
also verify exact dimensions/positions of all eight native V2 halls and exact
retained parameter bytes. RED/GREEN receipts are `/tmp/engram-factory-cad-*-red.txt`
and `/tmp/engram-factory-cad-inspection-green.txt`; actual look-04 export output is
`/tmp/engram-factory-cad-rendered-study-04.txt`. Ruff format/lint pass on this slice.
Root owns integrated gates, independent review, ledger, and final visual evidence.
No CAD-slice commit was made.

`ReplayFactory.FCMacro` now targets `rendered-final-08`. It is a disclosed staged
local Codex macro: load real V1, capture, edit its parameters/solids, recompute and
check, then capture and save the edited V2 in the same native document. It is now
synchronous, without GUI event pumping or timers. The requested camera mapping is retained in
`cad/projection-study-01.json`; its transform remains unchanged. GUI execution and
pixel framing require root verification. Stage02 produced an actual native V1
PNG; a later Qt accessibility crash prevented complete V2 export. The simplified
synchronous retry then succeeded at 01:25 on 2026-09-19, retained in film
`cad/native-replay-07`. Both native PNGs were inspected; the saved edited FCStd
reopened and matched accepted V2 and all eight unchanged halls. Its spreadsheet
alias remained editable, and pixel projection checks passed. Both native offscreen-render attempts
failed on this installation; no replacement render is claimed as native CAD.
The bounded `/tmp/engram-freecad-native-stage-01` copy is an older GUI-debug study,
not the latest accepted CAD. No permissions or TCC settings were changed.

The current actual GUI packet is `cad/native-replay-08`, bound to final08. Its
retained checks report both 1920×1080 native PNGs, the saved editable V2, all 103
native shapes matching the accepted export, and the same eight hall solids.
The native application crashed during later accessibility capture, after the
export completed; saved-document and image-projection checks independently
verified the retained packet. This supersedes replay07's input binding, without
erasing its successful study or earlier failures. Final encoded film review,
native final editorial export and root-gate completion remain separate.

Reproduction commands and limitations are in
`tools/swarm/visual/factory-cad/README.md`.
