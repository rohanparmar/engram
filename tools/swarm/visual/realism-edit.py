#!/usr/bin/env python3
"""Offline Seedance reference preparation and editorial conform, with no API calls.

Usage:
  python3 realism-edit.py plan --source factory-world-90s.mov --output plan.json
  python3 realism-edit.py prepare plan.json
  # Retain each provider original; set its provider_output path and accepted=true
  # only after visual review. Relative paths resolve beside plan.json.
  python3 realism-edit.py assemble plan.json --output realistic-world-90s.mov

The 30fps source must contain exactly 2700 frames. Physical shots are split at
camera cuts, and short reference clips receive a last-frame hold to 4 seconds.
A generated clip is first retimed to its PADDED reference duration and only
then trimmed to its original authored frame count. Provider frames are sampled
with duplication/drop, never optical-flow interpolation. This is an approximate
editorial conform: neither motion identity nor geometry fidelity is certified.
The original registered depth, points, occupancy, CAD and inspection intervals
are retained. At generated/retained joins, 9 frames default to a source composite
whose endpoint is the corresponding source frame; set source_join_frames=0
in the manifest to disable explicitly. Generated/generated cuts are unchanged.
Native CAD 49–53s remains a separate Resolve insert. No audio,
branding, provider call, purchase, or native editor operation happens here.
All outputs are new files; existing files and provider originals are preserved.
"""

import argparse
from fractions import Fraction
import hashlib
import json
import subprocess
from pathlib import Path

FPS = 30
TOTAL_FRAMES = 2700
PROTECTED = ((180, 480), (1290, 1590), (2265, 2385), (2430, 2460))
# Frame 1610 is the first sample at/after 53.65s. 39–43s is one continuous move.
PHYSICAL = (
    (0, 138),
    (138, 180),
    (480, 570),
    (570, 690),
    (690, 840),
    (840, 1170),
    (1170, 1290),
    (1590, 1610),
    (1610, 1710),
    (1710, 1779),
    (1779, 1812),
    (1812, 1830),
    (1830, 1950),
    (1950, 2160),
    (2160, 2220),
    (2220, 2265),
    (2385, 2430),
    (2460, 2490),
    (2490, 2700),
)


def make_shots():
    result = []
    for start, end in sorted((*PHYSICAL, *PROTECTED)):
        generated = (start, end) in PHYSICAL
        result.append(
            {
                "id": f"shot-{start:04d}-{end:04d}",
                "kind": "generated" if generated else "retained",
                "start": start,
                "end": end,
                "reference_frames": max(120, end - start) if generated else end - start,
                "provider_output": None,
                "accepted": False,
            }
        )
    return result


def validate_shots(shots):
    cursor, ids = 0, set()
    for shot in shots:
        start, end = shot["start"], shot["end"]
        if type(start) is not int or type(end) is not int or start != cursor or end <= start:
            raise ValueError("Shots must have integer, positive, contiguous frame ranges")
        expected_id = f"shot-{start:04d}-{end:04d}"
        if shot["id"] != expected_id or shot["id"] in ids:
            raise ValueError("Shot IDs must uniquely identify their frame ranges")
        ids.add(shot["id"])
        if shot["kind"] not in ("retained", "generated"):
            raise ValueError("Unknown shot kind")
        generated = shot["kind"] == "generated"
        if generated and any(start < b and end > a for a, b in PROTECTED):
            raise ValueError("Registered evidence cannot be replaced by generated pixels")
        expected = max(120, end - start) if generated else end - start
        if type(shot["reference_frames"]) is not int or shot["reference_frames"] != expected:
            raise ValueError("Reference frames must retain original motion plus tail padding")
        cursor = end
    if cursor != TOTAL_FRAMES:
        raise ValueError("Shots must cover exactly 2700 frames")


def conform_mapping(shot, info):
    rate, frames = Fraction(info["fps"]), info["frames"]
    if rate <= 0 or type(frames) is not int or frames <= 0:
        raise ValueError("Provider video must have a positive frame rate and frame count")
    duration = frames / rate
    normalized = shot["reference_frames"]
    kept = shot["end"] - shot["start"]
    return {
        "provider_frames": frames,
        "provider_fps": str(rate),
        "provider_duration": str(duration),
        "normalized_frames": normalized,
        "kept_frames": kept,
        "trimmed_tail_frames": normalized - kept,
        "timestamp_scale": str(Fraction(normalized, FPS) / duration),
        "method": "Linear frame-index retime to padded reference, then tail trim; duplicate/drop frames",
        "geometry_or_trajectory_verified": False,
    }


def provider_inputs(shots, root):
    result = {}
    for shot in shots:
        if shot["kind"] != "generated":
            continue
        if shot.get("accepted") is not True or not shot.get("provider_output"):
            raise ValueError(f"{shot['id']}: a visually accepted provider output is required")
        path = (root / shot["provider_output"]).resolve()
        if not path.is_file():
            raise FileNotFoundError(path)
        result[shot["id"]] = path
    return result


def source_join(shots, index, frames):
    if type(frames) is not int or not 0 <= frames <= FPS:
        raise ValueError("Source join length must be an integer from 0 to 30 frames")
    shot = shots[index]
    count = min(frames, shot["end"] - shot["start"])
    return {
        "first_frames": count if index > 0 and shots[index - 1]["kind"] == "retained" else 0,
        "last_frames": count
        if index + 1 < len(shots) and shots[index + 1]["kind"] == "retained"
        else 0,
    }


def source_weight(frame, count, join):
    first, last = join["first_frames"], join["last_frames"]
    start = 1 - frame / max(1, first - 1) if first else 0
    end = (frame - count + max(last, 2)) / max(1, last - 1) if last else 0
    return max(0, min(1, max(start, end)))


def source_weight_expression(count, join):
    first, last = join["first_frames"], join["last_frames"]
    start = f"1-T*30/{max(1, first - 1)}" if first else "0"
    end = f"(T*30-{count}+{max(last, 2)})/{max(1, last - 1)}" if last else "0"
    return f"max(0,min(1,max({start},{end})))"


def sha256(path):
    with Path(path).open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def probe(path):
    data = json.loads(
        subprocess.check_output(
            [
                "ffprobe",
                "-v",
                "error",
                "-select_streams",
                "v:0",
                "-count_frames",
                "-show_entries",
                "stream=width,height,avg_frame_rate,r_frame_rate,nb_read_frames,duration",
                "-of",
                "json",
                str(path),
            ]
        )
    )["streams"]
    if len(data) != 1:
        raise ValueError(f"Expected one video stream: {path}")
    stream = data[0]
    rate = Fraction(stream["avg_frame_rate"])
    if rate <= 0 or rate != Fraction(stream["r_frame_rate"]):
        raise ValueError(f"A constant positive video frame rate is required: {path}")
    return {
        "width": stream["width"],
        "height": stream["height"],
        "fps": str(rate),
        "frames": int(stream["nb_read_frames"]),
        "stream_duration": stream.get("duration"),
    }


def write_json(path, data):
    with Path(path).open("x") as output:
        json.dump(data, output, indent=2)
        output.write("\n")


def run_ffmpeg(arguments):
    subprocess.run(["ffmpeg", "-v", "error", "-nostdin", "-n", *map(str, arguments)], check=True)


def check_video(path, frames, size):
    info = probe(path)
    if info["frames"] != frames or Fraction(info["fps"]) != FPS:
        raise ValueError(f"Wrong frame count or rate: {path}: {info}")
    if (info["width"], info["height"]) != tuple(size):
        raise ValueError(f"Wrong frame dimensions: {path}: {info}")
    return info


def make_manifest(source):
    source = Path(source).resolve()
    info = probe(source)
    check_video(source, TOTAL_FRAMES, (info["width"], info["height"]))
    return {
        "schema_version": 1,
        "fps": FPS,
        "total_frames": TOTAL_FRAMES,
        "source_join_frames": 9,
        "source": {"path": str(source), "sha256": sha256(source), "probe": info},
        "shots": make_shots(),
    }


def load_manifest(path):
    data = json.loads(path.read_text())
    if (data.get("schema_version"), data.get("fps"), data.get("total_frames")) != (
        1,
        FPS,
        TOTAL_FRAMES,
    ):
        raise ValueError("Unsupported manifest format or timeline")
    validate_shots(data["shots"])
    source = Path(data["source"]["path"])
    if not source.is_absolute() or sha256(source) != data["source"]["sha256"]:
        raise ValueError("Source path must be absolute and match its retained hash")
    info = data["source"]["probe"]
    check_video(source, TOTAL_FRAMES, (info["width"], info["height"]))
    return data


def reference_path(root, shot):
    return root / "references" / f"{shot['id']}.mp4"


def prepare(path):
    data = load_manifest(path)
    shots = [s for s in data["shots"] if s["kind"] == "generated"]
    references = path.parent / "references"
    receipt = path.parent / "preparation-receipt.json"
    if references.exists() or receipt.exists():
        raise FileExistsError("Reference directory or preparation receipt already exists")
    references.mkdir()
    records = []
    size = (data["source"]["probe"]["width"], data["source"]["probe"]["height"])
    for shot in shots:
        count = shot["end"] - shot["start"]
        pad = shot["reference_frames"] - count
        output = reference_path(path.parent, shot)
        run_ffmpeg(
            [
                "-ss",
                f"{shot['start'] / FPS:.9f}",
                "-i",
                data["source"]["path"],
                "-map",
                "0:v:0",
                "-vf",
                f"trim=end_frame={count},setpts=PTS-STARTPTS,tpad=stop_mode=clone:stop={pad},setsar=1",
                "-frames:v",
                shot["reference_frames"],
                "-an",
                "-c:v",
                "libx264",
                "-preset",
                "medium",
                "-crf",
                "12",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+faststart",
                output,
            ]
        )
        info = check_video(output, shot["reference_frames"], size)
        records.append(
            {
                "id": shot["id"],
                "path": str(output),
                "sha256": sha256(output),
                "authored_frames": count,
                "tail_hold_frames": pad,
                "probe": info,
            }
        )
    write_json(receipt, {"source_sha256": data["source"]["sha256"], "references": records})


def assemble(path, output):
    data = load_manifest(path)
    inputs = provider_inputs(data["shots"], path.parent)
    receipt = output.with_suffix(".json")
    parts = output.parent / f"{output.stem}-segments"
    if any(p.exists() for p in (output, receipt, parts)):
        raise FileExistsError("Assembly output, receipt or segment directory already exists")
    output.parent.mkdir(parents=True, exist_ok=True)
    parts.mkdir()
    width, height = (data["source"]["probe"][key] for key in ("width", "height"))
    records = []
    for index, shot in enumerate(data["shots"]):
        count = shot["end"] - shot["start"]
        record = {
            "id": shot["id"],
            "kind": shot["kind"],
            "start": shot["start"],
            "end": shot["end"],
        }
        if shot["kind"] == "generated":
            source = inputs[shot["id"]]
            info = probe(source)
            if abs(info["width"] * height - info["height"] * width) > max(width, height) * 2:
                raise ValueError(f"Provider aspect ratio differs from reference: {source}")
            mapping = conform_mapping(shot, info)
            prefix = ["-i", source]
            filters = (
                f"setpts=N*{mapping['normalized_frames']}/({info['frames']}*30*TB),"
                f"fps=30:start_time=0,tpad=stop_mode=clone:stop=1,trim=end_frame={count},"
                f"setpts=N/(30*TB),scale={width}:{height}:flags=lanczos:out_color_matrix=bt709:out_range=tv,setsar=1"
            )
            record.update(
                provider_path=str(source),
                provider_sha256=sha256(source),
                provider_probe=info,
                mapping=mapping,
            )
        else:
            prefix = ["-ss", f"{shot['start'] / FPS:.9f}", "-i", data["source"]["path"]]
            filters = (
                f"trim=end_frame={count},setpts=PTS-STARTPTS,"
                "scale=out_color_matrix=bt709:out_range=tv,setsar=1"
            )
            record["provenance"] = (
                "Retained authored source representation; not generated measurements"
            )
        render_filter = ["-map", "0:v:0", "-vf", filters]
        if shot["kind"] == "generated":
            join = source_join(data["shots"], index, data.get("source_join_frames", 9))
            record["source_join"] = join
            if any(join.values()):
                prefix += ["-ss", f"{shot['start'] / FPS:.9f}", "-i", data["source"]["path"]]
                source_filter = (
                    f"trim=end_frame={count},setpts=PTS-STARTPTS,"
                    "scale=out_color_matrix=bt709:out_range=tv,setsar=1,settb=1/30,format=yuv422p10le"
                )
                # Both clocks must agree before the time-based blend expression.
                weight = source_weight_expression(count, join)
                graph = (
                    f"[0:v]{filters},settb=1/30,format=yuv422p10le[g];[1:v]{source_filter}[s];"
                    f"[g][s]blend=all_expr='A*(1-({weight}))+B*({weight})':shortest=1[v]"
                )
                render_filter = ["-filter_complex", graph, "-map", "[v]"]
                record["source_join_provenance"] = (
                    "Composite of corresponding original source frames and generated frames; "
                    "source weight is 1 at technical representation endpoints, 0 at interior edge."
                )
        segment = parts / f"{shot['id']}.mov"
        run_ffmpeg(
            [
                *prefix,
                *render_filter,
                "-frames:v",
                count,
                "-an",
                "-c:v",
                "prores_ks",
                "-profile:v",
                "3",
                "-pix_fmt",
                "yuv422p10le",
                "-color_primaries",
                "bt709",
                "-color_trc",
                "iec61966-2-1",
                "-colorspace",
                "bt709",
                "-color_range",
                "tv",
                segment,
            ]
        )
        check_video(segment, count, (width, height))
        record["conformed_sha256"] = sha256(segment)
        records.append(record)
    concat = parts / "concat.txt"
    concat.write_text("".join(f"file '{s['id']}.mov'\n" for s in data["shots"]))
    run_ffmpeg(
        ["-f", "concat", "-safe", "1", "-i", concat, "-map", "0:v:0", "-c:v", "copy", "-an", output]
    )
    info = check_video(output, TOTAL_FRAMES, (width, height))
    write_json(
        receipt,
        {
            "source": data["source"],
            "output": str(output),
            "output_sha256": sha256(output),
            "output_probe": info,
            "shots": records,
            "disclosure": "Authored generative concept imagery with retained synthetic sensing and CAD. "
            "Editorial retiming does not establish trajectory, object identity, contact or simulation fidelity.",
        },
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    plan = commands.add_parser("plan")
    plan.add_argument("--source", type=Path, required=True)
    plan.add_argument("--output", type=Path, required=True)
    for name in ("prepare", "assemble"):
        sub = commands.add_parser(name)
        sub.add_argument("manifest", type=Path)
        if name == "assemble":
            sub.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.command == "plan":
        write_json(args.output.resolve(), make_manifest(args.source))
    elif args.command == "prepare":
        prepare(args.manifest.resolve())
    else:
        assemble(args.manifest.resolve(), args.output.resolve())


if __name__ == "__main__":
    main()
