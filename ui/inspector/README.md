# Engram Studio — Time-Travel Belief & Evidence Debugger

`ui/inspector/` contains the zero-build, single-page **Engram Time-Travel Studio** (`index.html`, `studio.css`, `studio.js`).

## Quick Start

Launch the complete local tabletop demo + Studio in one command (zero Docker, zero PostgreSQL required):

```bash
./engram demo
```

Or serve the static Studio independently and connect to either a local demo server (`:8765`) or Fleet Hub `services/inspector-api` (`:8081`):

```bash
just inspector 4173
```

## Five Synchronized Panels

1. **Top Command Bar:** Auto-detects `Local Demo · Rust PyO3 / Python Kernel` vs. `Hub Connected` mode, provides human-readable Robot, Entity, and Predicate dropdowns, `Reset Demo`, and a single collapsible `Auth & Hub` drawer persisted in `sessionStorage`.
2. **Dual-Axis Bitemporal Scrubber:** Independent or locked `world_time` ($t_w$) and `record_time` ($t_r$) sliders with episode keyframe pills (`t=0s Observe`, `t=8s Spoof HOLD`, `t=15s Correction`, `t=21s Wipe ALLOW`) and Play/Pause playback.
3. **Camera Frame & L0–L3 Perceptual Viewport:** Renders `/api/v1/frames/{frame_id}.svg` synchronized to the scrubber alongside L0 (Blur/Exposure), L1 (FFT Spoof Forensics), L2 (Kinematics/Zone), and L3 (Provenance/OOB) guardrail badges and BLAKE3 frame digests.
4. **Interactive SVG Causal DAG & Decision Inspector:** Renders `Claims → L0–L3 Guard → Belief Cut → Cedar Policy → Commit Gate` with clickable node inspection, non-mutating **Counterfactual Policy/Mode Replay** (`POST /api/v1/authorize`), live **Signed Belief Correction** (`POST /api/v1/correct`), and one-click **Signed Proof Bundle JSON** download (`GET /api/v1/decisions/{id}/explain`).
5. **Un-Capped Event & Receipt Ledger:** Searchable, filterable append-only stream of observations, corrections, and Ed25519-signed decision receipts.
