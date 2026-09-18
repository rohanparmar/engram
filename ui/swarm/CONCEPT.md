# Solar workcell concept

`concept.html` is a separate, explicitly scripted concept presentation. Codex's
CAD activity, worker assignments, motion, handoffs, energy values, recovery and
completion are illustrative. They are not live model calls, physical execution,
canonical Engram events, verification evidence, or SW-32 campaign acceptance.
The existing authoritative viewer remains at `index.html`.

Run the existing swarm Vite development command and open `/concept.html`.
The 165-second sequence starts automatically unless reduced motion is preferred.
Space toggles playback and R replays while focus is outside interactive controls.
The timeline, six chapter buttons, playback speed, CAD overlay and four camera
presets are also available. Selecting a camera disables automatic chapter framing;
Auto camera restores it. Orbit and zoom are handled by the scene.

During the first 25 seconds, an illustrative **CAD workspace · Codex** window
shows a site sketch, assembly feature tree, service lanes and a 28-component
export. Its four operation stages start at 0, 6, 12 and 18 seconds and follow
playback and seeking. This is a scripted desktop visualization, not an embedded
CAD application or a record of actual executed tool calls.

For a repeatable view, open `/concept.html?t=80&autoplay=0`. The `t` query parameter
is bounded to 0–165 seconds. Playback and seeking use the same `ConceptWorld.setTime`
scene interface so the mission panel and scene follow the same scripted state.

The mission is four solar arrays and two equipment racks, using 28 components.
The six worker cards represent C1/C2 cargo, L1 lift, A1 assembly, I1 inspection and
S1 service. Their role labels and colors stay stable across chapters.

Use **Import world** to select a downloaded World Labs Marble splat environment
in SPZ, standalone RAD, PLY or SPLAT format, then optionally a GLB collider mesh for visual alignment.
No Marble world is bundled or implied by the temporary layout preview. Files are
read in the local browser; scale, height, yaw and X/Z offset controls align the imported scene. Files retain
their source axes by default; the optional vertical-axis flip rotates 180° on X.
Chunked RAD packages requiring companion assets are not supported by this route.
An imported collider is a visual reference in this concept, not evidence of a
physics or navigation integration. Import failures remain visible in the dialog.

Browser verification should cover playback/pause, seek to each chapter and back,
replay after completion, all camera presets, CAD visibility, keyboard shortcuts,
small-screen layout, and successful/failed imports with actual local files.
The integrated world implementation and its actual GPU browser behavior must be
verified together; a source-only check does not establish those outcomes.
