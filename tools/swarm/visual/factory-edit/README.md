# Native Resolve editorial preparation

This bounded tool makes editable, source-preserving FCPXML 1.7 timelines for
the authored factory concept film. It does not operate Resolve, change API
security preferences, invent a brand mark, add captions, or claim real robot
acoustics. Resolve finishing, listening and encoded-output review remain separate.

## Generate

Use a versioned, user-owned Movies project mirror for native Resolve. The native
study import stalled against Desktop paths and succeeded with media under
`/Users/rohanparmar/Movies/EngramDimensionalEdit07`; the exact cause of the
Desktop stall has not been established. Preserve the original Desktop project.
Copy the required `media/` and `source/audio-provenance/` into the mirror, and keep
`source/editorial/`, `renders/` and `resolve/` there too. Regenerate interchange
against that mirror so its media URLs and render paths use Movies; copying an
old XML without rewriting its absolute URLs is insufficient. No application
security preference change is part of this workaround.

From the repository root, with Python 3, FFmpeg and FFprobe on PATH:

```sh
python3 -m unittest discover -s tools/swarm/visual/factory-edit -v
python3 tools/swarm/visual/factory-edit/prepare.py \
  --project /Users/rohanparmar/Movies/EngramDimensionalEdit07 \
  --audio --allow-missing-source
```

`--allow-missing-source` prepares interchange against pending filenames and marks
them missing in the manifest. Omit it for the final media readiness check. The
Lua importer uses file readiness frozen by Python at generation time; regenerate
after new media arrive. Native restricted Lua has no `io` library. Expected sources:

- `media/shots/study-source12s.mov`: 360 frames, 1920×1080, 30 fps.
- `media/shots/factory-world-90s.mov`: 2,700 frames, 1920×1080, 30 fps.

Both are rendered from `ui/swarm/src/factory/film.ts`; the study already contains
the source 39–61s compression authored there. The editor applies no additional
retiming. `cut30` is five source selections: 0–2, 25–27, 35–38, 40–61 and 88–90
seconds. It preserves the complete 21-second discovery/sensing/CAD/rebuild chain
at source speed, including shared support before lift release. It is exactly
900 frames. The master preserves every source frame, split into editable shots.

When actual, matched native FreeCAD viewport PNGs are available, add
`--cad-v1 /absolute/v1.png --cad-v2 /absolute/v2.png`. The tool holds these original
stills for 2s each and replaces master 49–53s / cut 16–20s. Study 6–8s holds each
for 1s. These are hard-cut viewport stills, not an invented interactive recording.
Images are fit with black padding if aspect ratios differ. Inspect framing before
import. No CAD asset is substituted unless both existing PNGs are supplied.

Outputs go to `source/editorial/`; PCM 24-bit stereo 48 kHz stems and premixes go
to `media/audio/`. Source recordings and the older V2 project are preserved.
Rerunning replaces only these generated editorial outputs. For retained edit
versions use another `--project-name` and preserve generated files first.

## Native Resolve 21.1 Console

Open Workspace → Console, choose Lua, then load the generated script:

```lua
dofile("/Users/rohanparmar/Movies/EngramDimensionalEdit07/source/editorial/engram-resolve.lua")
engramEdit.import()
```

The script creates its uniquely named project if needed; it only reuses a current
project with that exact name. It imports the 12s study first, then the master and
cut when media are ready. Existing named timelines are preserved, not replaced.
Regenerate with a new project name to review changed interchange. Inspect every
cut, listen, and grade natively; no grade is invented by this helper.

Query installed formats/codecs, then use the returned identifiers. `dump` is the
standard Resolve/Fusion Console display helper. The codec dictionary maps display
names to IDs; do not pass a display name where an ID is required.

Alternatively, the generated standalone `import_study.lua` imports only the
study when invoked through Workspace → Scripts. The installed official README
documents this user-specific menu location:
`/Users/rohanparmar/Library/Application Support/Blackmagic Design/DaVinci Resolve/Fusion/Scripts/Utility/import_study.lua`.
The authoring tool does not install it. Although the README describes startup
enumeration, this installed app also displayed and executed newly copied menu
scripts without restart. `query_codecs.lua` is a separate read-only menu script
that prints actual codec identifiers to native stdout/ResolveDebug without `io`.

```lua
dump(engramEdit.formats())
dump(engramEdit.formats("mov"))
dump(resolve:GetProjectManager():GetCurrentProject():GetAudioRenderCodecs("mov"))
-- Replace the two tokens with returned codec IDs, e.g. the desired ProRes and PCM IDs.
engramEdit.queue("mov", "RETURNED_VIDEO_CODEC_ID", "RETURNED_AUDIO_CODEC_ID")
engramEdit.start()
dump(engramEdit.status())
engramEdit.export()
```

Exports target the existing local `renders/` and `resolve/` folders. The helper
queues only these timelines, renders only its returned job IDs, requests unique
output names and never deletes render jobs. The DRP has a unique UTC timestamp,
is checked absent by Python during generation, and exports only once per loaded
script. Regenerate for another export; do not reload an old script to reuse its
DRP path. The native export's failure result is checked. Export the DRP after
finishing changes. A queued job is not evidence of a completed
render; inspect status and FFprobe the resulting files. The root agent observed a
successful native 12s study import/render from Movies (1080p, 360 frames, AAC).
The full master and 30s exports still require their own native completion checks.
This authoring agent did not operate or audition the native project; the isolated
Lua test uses stub APIs and proves only control flow.

The installed native build rejected the optional
`ReplaceExistingFilesInPlace=false` and `UniqueFilenameStyle=1` render settings;
the helper omits both and requests `UseUniqueFilenames=true`. Root's actual native
Console probe on 2026-09-19 returned `true` separately for
`UseUniqueFilenames=true` and `AudioBitDepth=24`, and `false` for
`UniqueFilenameStyle=1`. The isolated Lua regression stub rejects both unsupported
keys and exercises import → queue → start with the accepted settings. The native
build also rejected the separate probe value
`VideoQuality="Best"`, which this helper does not send. Codec discovery reported
MOV/ProRes 422 HQ + LPCM and MP4/H.264 + AAC as available; pass the exact returned
IDs for the active installation. The combined settings dictionary remains checked
for failure. The individual property probes do not establish that the complete
settings dictionary will be accepted for every codec or timeline. A successful
mock queue is not proof of native codec support or a completed native render.

API authority: the installed official
`/Library/Application Support/Blackmagic Design/DaVinci Resolve/Developer/Scripting/README.md`
and adjacent `DaVinciResolveScript.pyi` for Resolve 21.1. No external API access or
Studio-only security preference change is required for the internal Console.
FCPXML syntax: [Apple FCPXML 1.7 DTD](https://developer.apple.com/library/archive/documentation/Miscellaneous/Conceptual/LegacyDTDsFinalCutPro/FCPXMLDTDv1.7/FCPXMLDTDv1.7.html).
DTD validation is not proof of a successful native import.

## Sound and provenance

`audio-mix.json` records exact cues, source-manifest digest, output hashes,
integrated loudness and true peak. The timeline imports separate effects and music
stems; the premix WAV is for listening/reference only and is not imported a second
time. No narration. Each shorter timeline gets a continuous score segment with
fades, instead of hard-cut music from the 90s mix. Study effects are re-timed by
the authored study mapping without pitching the recording.

Mechanical Foley is CC0 Brian MacIntosh/BMacZero and jwiese from the inspected
creator pages in `source/audio-provenance/audio-assets.json`. The motor loop has a
96ms linear end/start overlap because the original endpoints did not match.
Wheel rumble is original disclosed synthesis, not a field recording. Cue names
refer to authored movement/support events; this is sound design, not simulated
acoustic propagation. All source hashes are checked before mixing. Metering does
not establish subjective sound quality; native listening review is still needed.

The score is CC BY 4.0 and the following credit must appear in delivery/publication
copy, outside the no-text film:

> 'Origami' by Scott Buckley - released under CC-BY 4.0. www.scottbuckley.com.au

Do not publish the isolated score MP3. Creator/terms links and source hashes are
retained in the local source provenance manifest. There are no paid calls or
new account requirements. No application contracts or physical dispatch change.
