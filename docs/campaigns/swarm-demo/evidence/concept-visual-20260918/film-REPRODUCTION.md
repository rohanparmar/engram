# Reproduction source; regenerate footage/download licensed music

This small archive contains the editable HyperFrames film, fonts, runtime,
licenses, deterministic capture helper, and asset hashes. It deliberately
excludes raw world footage, isolated music, rendered MP4s and screenshots. It is
not an offline media bundle. The complete local project retains those assets.
The archive also excludes the `validation/` and `snapshots/` folders. Receipt
paths in `VALIDATION.md` refer to the complete local project or the repository's
separate evidence packet, not embedded ZIP entries. Earlier previews are local
history and are intentionally absent from this reproduction source archive.

## Requirements

- Node.js/npm, Python 3 and FFmpeg on PATH.
- A locally installed Google Chrome that Playwright can launch headlessly.
  The helper launches a separate browser without a user profile or login.
- Network access for npm dependencies and the official licensed music download.
- The Engram repository at the final source revision recorded in
  `PROVENANCE.md`, including its robot/site assets.

Playwright is pinned to `1.64.0-alpha-2026-09-14`, the version present in the
successful capture environment. HyperFrames is pinned to `0.8.47`. Exact
encoded bytes can vary across browser/GPU/FFmpeg platforms; this recipe
reproduces the scene timing and film construction, not a bit-identical encode.

## 1. Serve the original scripted world

Use a separate checkout of the exact film-source revision:

```sh
git clone https://github.com/rohanparmar/engram.git engram-film-source
git -C engram-film-source checkout fabe4aaa3c0a5c8d5b061a9e3a0dda334b70921c
cd engram-film-source
```

Do not change a working checkout that contains unrelated work. For a fresh checkout, follow the repo's
README bootstrap (`./scripts/bootstrap.sh`) to install its locked toolchain.
Then use the repository-managed Node/pnpm and root `pnpm-lock.yaml`:

```sh
./scripts/mise.sh exec -- pnpm install --frozen-lockfile
./scripts/mise.sh exec -- pnpm --dir ui/swarm exec vite \
  --host 127.0.0.1 --port 5192 --strictPort
```

The repository pins Node 24.19.0 and pnpm 11.20.0; it has no separate
`ui/swarm/package-lock.json`. A clean bootstrap/dependency installation was not
rerun for this film archive. These commands were checked against the actual
repository README, bootstrap script, package metadata and frozen root lock.
In the already installed local capture checkout, the parent used
`pnpm_config_verify_deps_before_run=warn` on the server invocation to avoid a
pnpm 11 execution-time automatic reinstall/esbuild approval mutation. That
local workaround does not replace the explicit frozen dependency install.

Leave that localhost server running. The capture route is
`http://127.0.0.1:5192/film.html?capture=1`. The query omits the source HUD because
the final film adds a persistent `SCRIPTED CONCEPT` disclosure. The standalone
source is still a scripted concept; this route does not dispatch robots.

## 2. Capture and encode all 1080 source frames

From this unpacked reproduction project:

```sh
npm ci
node scripts/capture-world.mjs --output capture/frames
ffmpeg -hide_banner -loglevel error -framerate 30 \
  -i capture/frames/frame-%05d.jpg -c:v libx264 -preset slow -crf 17 \
  -pix_fmt yuv420p -movflags +faststart assets/world-film.mp4
```

The capture helper seeks frame `n` to `n/30` seconds and saves JPEG quality 97
at 1920×1080. It waits for the film's explicit ready signal. For a bounded smoke
check, use `--start 0 --end 2 --output capture/smoke`. To resume a range use
`--start`/`--end`; all frames from 0 through 1079 must exist before encoding.

The original observed capture used the same `captureFilm` function in a
Playwright CLI `run-code` session, in sequential 120-frame chunks. This archive
includes a simpler direct runner around that identical function. Its bounded
smoke-check result is recorded in `VALIDATION.md`; a full direct-runner
recapture is not implied unless explicitly recorded there.

## 3. Acquire the licensed music

```sh
sh scripts/fetch-music.sh
```

This downloads the unmodified official MP3 and verifies its recorded SHA-256.
A mismatch stops the script. Review the upstream file instead of bypassing the
check. Retain the required credit in any public upload description:

> 'Origami' by Scott Buckley - released under CC-BY 4.0. www.scottbuckley.com.au

Full source and license links are in `PROVENANCE.md`.

## 4. Rebuild, validate and render

```sh
node build-scenes.mjs
npx hyperframes@0.8.47 check --strict --snapshots \
  --at 0,0.4,1.5,2.95,3.05,3.5,6,8.95,9.05,12,14.95,15.05,19,22.95,23.05,24.15,24.25,25.5,26.7,27.95,28.05,30,31.95,32.05,34,35.95
npx hyperframes@0.8.47 render --output renders/engram-swarm-v2.mp4 \
  --fps 30 --quality delivery --workers 2
```

For encoded-media checks, install NumPy and Pillow in a local Python environment
and run `python3 verify-output.py`. This checks dimensions, frame count, full
decode, all-frame disclosure persistence and extracts the review contact sheet.
It cannot establish physical safety, robot task acceptance or realistic physics.

`SOURCE-MANIFEST.json` verifies the archive's embedded source files.
`assets/manifest.json` additionally records the original external media hashes;
regenerated footage may differ in bytes while preserving its authored behavior.
