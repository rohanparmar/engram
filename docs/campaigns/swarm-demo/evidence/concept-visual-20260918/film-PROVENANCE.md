# Engram film V2 provenance

Recorded 2026-09-18. This is a scripted concept film, not LIVE robot acceptance.
The illustrated CAD request is authored for this presentation; it is not a
recording of Codex issuing CAD commands. The final label states that world
import is prepared. No downloaded World Labs environment is shown.

## Original world footage

`assets/world-film.mp4` is the new 36-second, 1920×1080 original capture
supplied by the parent build agent from frozen source commit `fabe4aaa3c0a5c8d5b061a9e3a0dda334b70921c`.
The parent reports 1080 deterministic seeked frames, encoded as H.264 CRF 17,
rather than wall-clock recording. `validation/source-ffprobe.json` independently
records the actual received media metadata; `assets/manifest.json` records its hash. The source capture has no
HUD; the final composition owns the persistent `SCRIPTED CONCEPT` disclosure.

The world uses the Engram visual rebuild's detailed UR5e and Unitree Go2
geometry, original site elements, and Poly Haven materials. Asset licenses and
conversion provenance live with that source in
`ui/swarm/public/assets/concept/PROVENANCE.md`. No X reference video is copied.

## Music

- Title: **Origami**, Scott Buckley (2025).
- [Official track page](https://www.scottbuckley.com.au/library/origami/).
- [Official MP3](https://www.scottbuckley.com.au/library/wp-content/uploads/2025/10/Origami.mp3).
- [Artist use terms](https://www.scottbuckley.com.au/library/using-this-music/).
- [Creative Commons Attribution 4.0](https://creativecommons.org/licenses/by/4.0/).
- Local: `assets/audio/Origami-Scott-Buckley.mp3`, unchanged original download.
- Film edit: first 36 seconds; 0.65 gain; 0.8-second fade in and 2.2-second
  fade out starting at 33.8 seconds. No narration and no synthetic oscillator
  effects. Metadata and measured source levels are in `audio_meta.json`.

Credit for any public upload description:

> 'Origami' by Scott Buckley - released under CC-BY 4.0. www.scottbuckley.com.au

The film itself also shows this credit. For YouTube, retain the description
credit as the artist requests. Do not submit this music to Content ID, resell
or publicly distribute the isolated MP3, or publish it as a standalone music
upload. A source archive intended for public distribution should exclude the
isolated music file and retain its acquisition URL and credit instead.

The official source description informed the selection. Signal levels were
measured; no subjective listening evaluation is claimed.

## Fonts

Local unmodified fonts from the Google Fonts repository, downloaded 2026-09-18:

- [Archivo Black regular](https://github.com/google/fonts/tree/main/ofl/archivoblack)
  → `assets/fonts/ArchivoBlack-Regular.ttf`.
- [IBM Plex Mono regular](https://github.com/google/fonts/tree/main/ofl/ibmplexmono)
  → `assets/fonts/IBMPlexMono-Regular.ttf`.

Both use the SIL Open Font License 1.1. Full downloaded OFL files are adjacent
to the fonts. `assets/manifest.json` records the exact local bytes and SHA-256;
the source URLs identify upstream main at the download date, not a pinned
source commit.

## Runtime and authored design

HyperFrames CLI is pinned to **0.8.47** in `package.json`. Local GSAP **3.14.2** is copied
unchanged from the earlier project vendor asset; its embedded version banner,
adjacent README and [standard license](https://gsap.com/standard-license) apply.
The old project remains unchanged.

All typography, illustrative CAD vector geometry, motion timing, and scene
copy are authored for this film. No official Engram logo is invented. The
close is a typographic wordmark. The world footage is full-frame with no crop,
blur, LUT or color treatment; a local ivory title wash supports text contrast.
The source world already supplies the intended daylight/material appearance.

Subcompositions use native core timing and paused GSAP timelines. The only
video lives at root scene time zero, and HyperFrames owns media playback.
Text uses opacity rather than `autoAlpha`, avoiding visibility leakage across
timed scene boundaries observed in the earlier project.

The lean reproduction archive copies the Engram repository's
`tools/swarm/visual/capture-film.mjs` helper unchanged. Its repository Apache
2.0 license is included as `licenses/Engram-Apache-2.0.txt`. The direct
Playwright wrapper is a local adaptation; it launches a separate local Chrome
and calls that same helper. See `REPRODUCTION.md` for the capture and encode
recipe and `VALIDATION.md` for the bounded smoke check actually performed.
