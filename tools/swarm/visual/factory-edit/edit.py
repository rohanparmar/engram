"""Frame-based native Resolve interchange. This does not operate Resolve."""

import xml.etree.ElementTree as ET

FPS = 30
DURATION = {"master90": 2700, "cut30": 900, "study12": 360}
SHOT_BOUNDARIES = [
    0,
    138,
    240,
    330,
    480,
    570,
    690,
    840,
    1170,
    1230,
    1290,
    1344,
    1383,
    1410,
    1590,
    1710,
    1830,
    1950,
    2160,
    2220,
    2265,
    2385,
    2490,
    2640,
    2700,
]


def make_plan(kind):
    if kind == "cut30":
        selections = [
            (0, 60, "site_geography"),
            (750, 60, "fleet_scale"),
            (1050, 90, "custody_seating"),
            (1200, 630, "discovery_to_revised_construction"),
            (2640, 60, "final_world_hold"),
        ]
    elif kind == "master90":
        selections = [
            (a, b - a, f"world_{a:04d}_{b:04d}")
            for a, b in zip(SHOT_BOUNDARIES, SHOT_BOUNDARIES[1:])
        ]
    elif kind == "study12":
        selections = [(0, 360, "causal_loop_study")]
    else:
        raise ValueError(f"Unknown timeline: {kind}")
    clips, offset = [], 0
    for start, duration, label in selections:
        clips.append(
            dict(asset="world", start=start, duration=duration, offset=offset, label=label)
        )
        offset += duration
    return clips


def clock(frames):
    return f"{frames}/30s"


def replace_range(clips, start, duration, asset):
    end = start + duration
    if start < 0 or duration <= 0 or end > sum(c["duration"] for c in clips):
        raise ValueError("Insert must replace a positive range inside the timeline")
    result = []
    for clip in clips:
        a, b = clip["offset"], clip["offset"] + clip["duration"]
        if b <= start or a >= end:
            result.append(clip.copy())
            continue
        if a < start:
            result.append({**clip, "duration": start - a})
        if b > end:
            result.append(
                {**clip, "offset": end, "start": clip["start"] + end - a, "duration": b - end}
            )
    result.append(
        dict(asset=asset, offset=start, start=0, duration=duration, label="native_CAD_viewport")
    )
    return sorted(result, key=lambda c: c["offset"])


def map_cues(kind, cues):
    # Study is already rendered with film.ts's authored time mapping. Sound is
    # rebuilt at destination length instead of pitching up recorded machines.
    if kind == "study12":
        keys = [
            (0, 1170),
            (60, 1290),
            (105, 1344),
            (150, 1410),
            (240, 1590),
            (300, 1710),
            (360, 1830),
        ]

        def destination(source):
            for (a, x), (b, y) in zip(keys, keys[1:]):
                if x <= source <= y:
                    return round(a + (source - x) * (b - a) / (y - x))
            raise ValueError("Source outside study")

        result = []
        for cue in cues:
            a, b = max(1170, cue["start"]), min(1830, cue["start"] + cue["duration"])
            if a < b:
                result.append(
                    {
                        **cue,
                        "start": destination(a),
                        "duration": destination(b) - destination(a),
                        "source_start": a,
                    }
                )
        return result
    result = []
    for clip in make_plan(kind):
        for cue in cues:
            a = max(clip["start"], cue["start"])
            b = min(clip["start"] + clip["duration"], cue["start"] + cue["duration"])
            if a < b:
                result.append(
                    {
                        **cue,
                        "start": clip["offset"] + a - clip["start"],
                        "duration": b - a,
                        "source_start": a,
                        "trim": a - cue["start"],
                    }
                )
    return result


def make_fcpxml(kind, clips, media, audio):
    root = ET.Element("fcpxml", version="1.7")
    resources = ET.SubElement(root, "resources")
    ET.SubElement(
        resources,
        "format",
        id="r1",
        name="FFVideoFormat1080p30",
        frameDuration="1/30s",
        width="1920",
        height="1080",
    )
    ids = {}
    for key, path in media.items():
        ids[key] = f"r{len(ids) + 2}"
        length = (
            (360 if kind == "study12" else 2700)
            if key == "world"
            else max(c["start"] + c["duration"] for c in clips if c["asset"] == key)
        )
        ET.SubElement(
            resources,
            "asset",
            id=ids[key],
            name=path.stem,
            src=path.resolve().as_uri(),
            start="0s",
            duration=clock(length),
            hasVideo="1",
            format="r1",
        )
    for key, path in audio.items():
        ids[key] = f"r{len(ids) + 2}"
        ET.SubElement(
            resources,
            "asset",
            id=ids[key],
            name=path.stem,
            src=path.resolve().as_uri(),
            start="0s",
            duration=clock(DURATION[kind]),
            hasAudio="1",
            audioSources="1",
            audioChannels="2",
            audioRate="48000",
        )
    event = ET.SubElement(ET.SubElement(root, "library"), "event", name="Engram dimensional film")
    project = ET.SubElement(event, "project", name=f"ENGRAM_{kind}")
    sequence = ET.SubElement(
        project,
        "sequence",
        format="r1",
        duration=clock(DURATION[kind]),
        tcStart="0s",
        tcFormat="NDF",
        audioLayout="stereo",
        audioRate="48k",
    )
    spine = ET.SubElement(sequence, "spine")
    for index, clip in enumerate(clips):
        item = ET.SubElement(
            spine,
            "asset-clip",
            ref=ids[clip["asset"]],
            name=clip["label"],
            offset=clock(clip["offset"]),
            start=clock(clip["start"]),
            duration=clock(clip["duration"]),
            srcEnable="video",
            format="r1",
        )
        if index == 0:
            for lane, (key, _) in enumerate(audio.items(), 1):
                ET.SubElement(
                    item,
                    "asset-clip",
                    ref=ids[key],
                    name=key,
                    lane=str(-lane),
                    offset=clock(clip["start"]),
                    start="0s",
                    duration=clock(DURATION[kind]),
                    srcEnable="audio",
                    audioRole=key,
                )
    ET.indent(root)
    return (
        b'<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE fcpxml>\n'
        + ET.tostring(root, encoding="utf-8")
        + b"\n"
    )
