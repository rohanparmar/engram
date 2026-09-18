"""Build local editorial artifacts; --allow-missing-source makes a clearly pending plan."""

import argparse
import json
import shutil
import subprocess
from datetime import datetime, timezone
from pathlib import Path

from audio import digest, make_audio
from edit import DURATION, make_fcpxml, make_plan, replace_range


def lua_literal(value):
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False)
    if isinstance(value, list):
        return "{" + ",".join(lua_literal(v) for v in value) + "}"
    if isinstance(value, dict):
        return (
            "{" + ",".join(f"[{lua_literal(k)}]={lua_literal(v)}" for k, v in value.items()) + "}"
        )
    return str(value)


def probe_video(path, frames):
    probe = json.loads(
        subprocess.check_output(
            ["ffprobe", "-v", "error", "-show_streams", "-of", "json", str(path)]
        )
    )
    stream = next(s for s in probe["streams"] if s["codec_type"] == "video")
    if (stream["width"], stream["height"], stream["r_frame_rate"], int(stream["nb_frames"])) != (
        1920,
        1080,
        "30/1",
        frames,
    ):
        raise ValueError(f"Expected {frames} frames of 1920x1080 at 30fps: {path}")
    return dict(path=str(path), sha256=digest(path), probe=stream, status="PRESENT_AND_PROBED")


def cad_hold(first, second, output, seconds):
    subprocess.run(
        [
            "ffmpeg",
            "-v",
            "error",
            "-y",
            "-loop",
            "1",
            "-framerate",
            "30",
            "-t",
            str(seconds / 2),
            "-i",
            str(first),
            "-loop",
            "1",
            "-framerate",
            "30",
            "-t",
            str(seconds / 2),
            "-i",
            str(second),
            "-filter_complex",
            "[0:v]scale=1920:1080:force_original_aspect_ratio=decrease,pad=1920:1080:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1[a];"
            "[1:v]scale=1920:1080:force_original_aspect_ratio=decrease,pad=1920:1080:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1[b];"
            "[a][b]concat=n=2:v=1:a=0[v]",
            "-map",
            "[v]",
            "-frames:v",
            str(seconds * 30),
            "-c:v",
            "prores_ks",
            "-profile:v",
            "2",
            "-pix_fmt",
            "yuv422p10le",
            str(output),
        ],
        check=True,
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", type=Path, required=True)
    parser.add_argument("--project-name", default="Engram Dimensional Editorial 20260919")
    parser.add_argument("--allow-missing-source", action="store_true")
    parser.add_argument(
        "--audio", action="store_true", help="Generate all three effects/music/premix sets"
    )
    parser.add_argument("--cad-v1", type=Path)
    parser.add_argument("--cad-v2", type=Path)
    args = parser.parse_args()
    project = args.project.resolve()
    output = project / "source/editorial"
    output.mkdir(parents=True, exist_ok=True)
    if bool(args.cad_v1) != bool(args.cad_v2):
        parser.error("Both real native CAD viewport PNGs are required")
    if args.audio:
        (output / "audio-mix.json").write_text(json.dumps(make_audio(project), indent=2) + "\n")
    report = dict(
        project_name=args.project_name,
        fps=30,
        resolution=[1920, 1080],
        status="PREPARED_NOT_IMPORTED_OR_AUDITIONED",
        approved_mark="deferred by user; no invented mark",
        resolve_api_source="Installed Resolve 21.1 Scripting README.md and DaVinciResolveScript.pyi",
        native_cad="not supplied; scene CAD representation retained",
        timelines={},
    )
    cad = {}
    if args.cad_v1:
        for path in (args.cad_v1, args.cad_v2):
            if not path.is_file() or path.suffix.lower() != ".png":
                parser.error(f"Expected existing native viewport PNG: {path}")
        report["native_cad"] = dict(
            type="held native viewport stills, not interactive screen recording",
            sources=[
                dict(path=str(path.resolve()), sha256=digest(path))
                for path in (args.cad_v1, args.cad_v2)
            ],
        )
        for seconds in (2, 4):
            path = output / f"native-cad-held-states-{seconds}s.mov"
            cad_hold(args.cad_v1, args.cad_v2, path, seconds)
            cad[seconds] = path
    entries = []
    for kind in ("study12", "master90", "cut30"):
        source = (
            project
            / "media/shots"
            / ("study-source12s.mov" if kind == "study12" else "factory-world-90s.mov")
        )
        frames = 360 if kind == "study12" else 2700
        if source.exists():
            source_info = probe_video(source, frames)
        elif args.allow_missing_source:
            source_info = dict(path=str(source), status="MISSING_EXPECTED_SOURCE_DO_NOT_RENDER")
        else:
            raise FileNotFoundError(source)
        clips = make_plan(kind)
        media = dict(world=source)
        if cad:
            start, length = {"master90": (1470, 120), "cut30": (480, 120), "study12": (180, 60)}[
                kind
            ]
            clips = replace_range(clips, start, length, "cad")
            media["cad"] = cad[length // 30]
        audio = {
            stem: project / "media/audio" / f"EDITORIAL-{kind}-{stem}.wav"
            for stem in ("effects", "music")
        }
        for path in audio.values():
            if not path.exists():
                raise FileNotFoundError(f"Run with --audio before interchange: {path}")
        xml = output / f"ENGRAM-{kind}.fcpxml"
        xml.write_bytes(make_fcpxml(kind, clips, media, audio))
        report["timelines"][kind] = dict(
            frames=DURATION[kind],
            seconds=DURATION[kind] / 30,
            clips=clips,
            source=source_info,
            xml=str(xml),
            xml_sha256=digest(xml),
            audio={k: dict(path=str(v), sha256=digest(v)) for k, v in audio.items()},
        )
        entries.append(
            dict(
                name=f"ENGRAM_{kind}",
                frames=DURATION[kind],
                xml=str(xml),
                required=[str(p) for p in [*media.values(), *audio.values()]],
                ready=all(p.is_file() for p in [xml, *media.values(), *audio.values()]),
            )
        )
    (output / "editorial-manifest.json").write_text(json.dumps(report, indent=2) + "\n")
    # Native menu Lua has no io library. Reserve a fresh export destination here;
    # the native API reports export failure, and one loaded script exports once.
    timestamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S%fZ")
    drp = project / "resolve" / f"{args.project_name}-{timestamp}.drp"
    if drp.exists():
        raise FileExistsError(drp)
    config = {
        "name": args.project_name,
        "timelines": entries,
        "export_dir": str(project / "renders"),
        "drp": str(drp),
        "generated_at_utc": timestamp,
    }
    template = Path(__file__).with_name("resolve.lua").read_text()
    script = "local config = " + lua_literal(config) + "\n" + template
    (output / "engram-resolve.lua").write_text(script)
    (output / "import_study.lua").write_text(script + '\nengramEdit.import("ENGRAM_study12")\n')
    shutil.copyfile(Path(__file__).with_name("query_codecs.lua"), output / "query_codecs.lua")
    shutil.copyfile(Path(__file__).with_name("README.md"), output / "README.md")
    print(output)


if __name__ == "__main__":
    main()
