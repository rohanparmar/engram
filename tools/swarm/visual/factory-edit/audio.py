"""Prepare traceable, conservative editorial stems; listening remains required."""

import array
import hashlib
import json
import subprocess
from pathlib import Path

from edit import DURATION, map_cues


def digest(path):
    with Path(path).open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").hexdigest()


def run(args, **kwargs):
    return subprocess.run(args, check=True, capture_output=True, **kwargs)


def crossfaded_motor(source, output):
    samples = array.array(
        "f",
        run(
            [
                "ffmpeg",
                "-v",
                "error",
                "-i",
                str(source),
                "-ac",
                "2",
                "-ar",
                "48000",
                "-f",
                "f32le",
                "-",
            ]
        ).stdout,
    )
    overlap = 4608  # 96 ms; fixes the inspected source's nonmatching endpoints.
    frames = len(samples) // 2
    loop = samples[overlap * 2 : (frames - overlap) * 2]
    for frame in range(overlap):
        weight = frame / (overlap - 1)
        for channel in range(2):
            loop.append(
                samples[(frames - overlap + frame) * 2 + channel] * (1 - weight)
                + samples[frame * 2 + channel] * weight
            )
    run(
        [
            "ffmpeg",
            "-v",
            "error",
            "-y",
            "-f",
            "f32le",
            "-ar",
            "48000",
            "-ac",
            "2",
            "-i",
            "-",
            "-c:a",
            "pcm_s24le",
            str(output),
        ],
        input=loop.tobytes(),
    )


def sound_cues():
    cues = []

    def add(name, asset, start, end, gain, loop=False):
        cues.append(
            dict(
                name=name,
                asset=asset,
                start=round(start * 30),
                duration=round((end - start) * 30),
                gain_db=gain,
                loop=loop,
            )
        )

    for name, start, end, gain in [
        ("opening_survey_travel", 4.6, 6, -5),
        ("setout_travel", 16, 19, -5),
        ("carrier_approach", 23, 28, -2),
        ("survey_conflict_approach", 39, 42.9, -3),
        ("revised_setout_travel", 53, 57, -5),
        ("revised_construction_travel", 57, 61, -4),
        ("service_arrival", 61, 65, -3),
        ("service_store_travel", 66.05, 66.95, -8),
        ("service_empty_travel", 67.15, 68.8, -8),
        ("service_spare_travel", 69, 69.9, -8),
        ("service_departure", 71, 72, -6),
    ]:
        add(name, "AUTHORED-SYNTHESIS-wheel-rolling-rumble-12s.wav", start, end, gain)
    for name, start, end, gain in [
        ("carrier_drive", 23, 27.8, -21),
        ("shared_lift_raise", 31, 34, -18),
        ("shared_lift_lower", 35, 35.8, -18),
        ("revised_build_drive", 57, 61, -23),
        ("battery_extract", 65.35, 66.95, -19),
        ("service_empty_return", 67.15, 68.8, -24),
        ("battery_insert", 69, 70.6, -19),
    ]:
        add(name, "EDITORIAL-motor-crossfaded-loop.wav", start, end, gain, True)
    for name, start, asset, gain in [
        ("carrier_lift_shared_support", 30.8, "lightclunk1", -9),
        ("jig_receives_component", 35.8, "clank1", -12),
        ("lifts_release_to_jig", 36.5, "squeakyclick1", -12),
        ("used_battery_fork_custody", 65.35, "lightclunk1", -10),
        ("used_battery_rack_custody", 66.95, "mechanical2", -8),
        ("spare_battery_fork_custody", 69, "lightclunk1", -10),
        ("spare_battery_carrier_custody", 70.6, "clank1", -12),
    ]:
        add(name, f"bmaczero-{asset}.wav", start, start + 0.9, gain)
    return cues


def measure(path):
    result = run(
        [
            "ffmpeg",
            "-hide_banner",
            "-nostats",
            "-i",
            str(path),
            "-af",
            "loudnorm=I=-18:TP=-2:LRA=11:print_format=json",
            "-f",
            "null",
            "-",
        ],
        text=True,
    )
    text = result.stderr
    stats = json.loads(text[text.rfind("{") : text.rfind("}") + 1])
    return dict(
        integrated_lufs=float(stats["input_i"]),
        true_peak_dbtp=float(stats["input_tp"]),
        loudness_range_lu=float(stats["input_lra"]),
        sha256=digest(path),
        bytes=path.stat().st_size,
    )


def make_audio(project):
    folder = project / "media/audio"
    provenance = json.loads((project / "source/audio-provenance/audio-assets.json").read_text())
    for asset in provenance["assets"]:
        path = project / asset["path"]
        if digest(path) != asset["sha256"]:
            raise ValueError(f"Audio source hash mismatch: {path}")
    loop = folder / "EDITORIAL-motor-crossfaded-loop.wav"
    crossfaded_motor(folder / "jwiese-motor-loop.flac", loop)
    report = dict(
        auditioned=False,
        status="metered editorial premix; native listening review pending",
        description="Recorded CC0 mechanism Foley and original synthesized wheel texture, not recordings of pictured robots.",
        source_provenance="source/audio-provenance/audio-assets.json",
        source_provenance_sha256=digest(project / "source/audio-provenance/audio-assets.json"),
        credit="'Origami' by Scott Buckley - released under CC-BY 4.0. www.scottbuckley.com.au",
        loop=dict(
            path=str(loop),
            sha256=digest(loop),
            overlap_ms=96,
            method="linear overlap of original end/start",
        ),
        cue_basis="factory/state.ts authored support transitions; travel/lift intervals aligned to film.ts, not acoustic simulation",
        timelines={},
    )
    for kind, frames in DURATION.items():
        duration = frames / 30
        cues = sound_cues() if kind == "master90" else map_cues(kind, sound_cues())
        effects, music, premix = [
            folder / f"EDITORIAL-{kind}-{stem}.wav" for stem in ("effects", "music", "premix")
        ]
        args = [
            "ffmpeg",
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            f"anullsrc=r=48000:cl=stereo:d={duration}",
        ]
        graph = ["[0:a]anull[base]"]
        for index, cue in enumerate(cues, 1):
            if cue.get("loop"):
                args += ["-stream_loop", "-1"]
            args += ["-i", str(folder / cue["asset"])]
            length = cue["duration"] / 30
            fade = min(0.08, length / 3)
            trim = 0 if cue.get("loop") else cue.get("trim", 0) / 30
            graph.append(
                f"[{index}:a]aresample=48000,aformat=channel_layouts=stereo,atrim=start={trim}:duration={length},"
                f"asetpts=PTS-STARTPTS,apad=whole_dur={length},atrim=duration={length},"
                f"volume={cue['gain_db']}dB,afade=t=in:d={min(fade, 0.005) if not cue.get('loop') else fade},"
                f"afade=t=out:st={length - fade}:d={fade},adelay={cue['start'] * 1600}S:all=1[c{index}]"
            )
        graph.append(
            "[base]"
            + "".join(f"[c{i}]" for i in range(1, len(cues) + 1))
            + f"amix=inputs={len(cues) + 1}:normalize=0,volume=6dB,atrim=duration={duration}[effects]"
        )
        run(
            args
            + [
                "-filter_complex",
                ";".join(graph),
                "-map",
                "[effects]",
                "-c:a",
                "pcm_s24le",
                str(effects),
            ]
        )
        run(
            [
                "ffmpeg",
                "-v",
                "error",
                "-y",
                "-i",
                str(folder / "Origami-Scott-Buckley.mp3"),
                "-af",
                f"atrim=duration={duration},asetpts=PTS-STARTPTS,volume=-6dB,afade=t=in:d=1.2,afade=t=out:st={duration - 2}:d=2",
                "-ar",
                "48000",
                "-ac",
                "2",
                "-c:a",
                "pcm_s24le",
                str(music),
            ]
        )
        run(
            [
                "ffmpeg",
                "-v",
                "error",
                "-y",
                "-i",
                str(effects),
                "-i",
                str(music),
                "-filter_complex",
                "[0:a][1:a]amix=inputs=2:normalize=0[a]",
                "-map",
                "[a]",
                "-c:a",
                "pcm_s24le",
                str(premix),
            ]
        )
        measurements = {
            name: dict(path=str(path), **measure(path))
            for name, path in [("effects", effects), ("music", music), ("premix", premix)]
        }
        if measurements["premix"]["true_peak_dbtp"] > -2:
            raise ValueError(f"{kind} premix exceeds -2 dBTP; lower gains before delivery")
        report["timelines"][kind] = dict(
            frames=frames,
            samples=frames * 1600,
            cues=cues,
            stems=measurements,
            effects_bus_gain_db=6,
            music_gain_db=-6,
            music_edit="continuous score opening, faded; not a chopped master mix",
        )
    return report
