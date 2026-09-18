"""Offline editorial contracts; provider pixels are not robotics evidence."""

import copy
from fractions import Fraction
import tempfile
import json
import shutil
import subprocess
import sys
import importlib.util
from pathlib import Path
import unittest

SPEC = importlib.util.spec_from_file_location(
    "realism_edit", Path(__file__).with_name("realism-edit.py")
)
REALISM = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(REALISM)


class RealismEditTest(unittest.TestCase):
    def test_plan_covers_90_seconds_and_keeps_registered_evidence(self):
        shots = REALISM.make_shots()
        REALISM.validate_shots(shots)
        self.assertEqual(shots[0]["start"], 0)
        self.assertEqual(shots[-1]["end"], 2700)
        retained = [(s["start"], s["end"]) for s in shots if s["kind"] == "retained"]
        self.assertEqual(retained, [(180, 480), (1290, 1590), (2265, 2385), (2430, 2460)])
        self.assertEqual(sum(s["end"] - s["start"] for s in shots), 2700)
        generated = [s for s in shots if s["kind"] == "generated"]
        self.assertEqual(len(generated), 19)
        self.assertEqual(sum(s["reference_frames"] for s in generated), 2718)
        # Camera switch at53.65s is between samples: frame1609 precedes it.
        self.assertIn((1590, 1610), [(s["start"], s["end"]) for s in generated])

    def test_invalid_coverage_and_generated_evidence_are_rejected(self):
        mutations = [
            lambda s: s[1].update(start=139),
            lambda s: s[1].update(start=137),
            lambda s: s[-1].update(end=2701),
            lambda s: s[0].update(start=0.5),
            lambda s: s[1].update(id=s[0]["id"]),
            lambda s: s[2].update(kind="generated", reference_frames=300),
            lambda s: s[1].update(reference_frames=42),
        ]
        for mutate in mutations:
            shots = copy.deepcopy(REALISM.make_shots())
            mutate(shots)
            with self.subTest(mutation=mutations.index(mutate)), self.assertRaises(ValueError):
                REALISM.validate_shots(shots)

    def test_provider_retime_restores_padded_duration_before_short_shot_trim(self):
        short = REALISM.make_shots()[1]  # 42 authored frames +78 padded frames
        mapping = REALISM.conform_mapping(short, {"fps": "24/1", "frames": 92})
        self.assertEqual(mapping["normalized_frames"], 120)
        self.assertEqual(mapping["kept_frames"], 42)
        self.assertEqual(mapping["trimmed_tail_frames"], 78)
        self.assertEqual(Fraction(mapping["provider_duration"]), Fraction(23, 6))
        self.assertEqual(Fraction(mapping["timestamp_scale"]), Fraction(24, 23))
        # Incorrect direct squeeze-to-shot would produce42/115, losing the timing.
        self.assertNotEqual(Fraction(mapping["timestamp_scale"]), Fraction(42, 115))
        for invalid in ({"fps": "0/1", "frames": 92}, {"fps": "24/1", "frames": 0}):
            with self.assertRaises(ValueError):
                REALISM.conform_mapping(short, invalid)

    def test_assembly_requires_existing_visually_accepted_provider_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            shots = REALISM.make_shots()
            for shot in shots:
                if shot["kind"] == "generated":
                    shot["provider_output"] = "provider.mp4"
                    shot["accepted"] = True
            with self.assertRaises(FileNotFoundError):
                REALISM.provider_inputs(shots, root)
            (root / "provider.mp4").touch()
            shots[0]["accepted"] = False
            with self.assertRaises(ValueError):
                REALISM.provider_inputs(shots, root)
            shots[0]["accepted"] = True
            inputs = REALISM.provider_inputs(shots, root)
            self.assertEqual(len(inputs), 19)
            self.assertTrue(all(p == root / "provider.mp4" for p in inputs.values()))

    def test_only_evidence_boundaries_restore_exact_source_endpoints(self):
        shots = REALISM.make_shots()
        before = REALISM.source_join(shots, 1, 9)
        after = REALISM.source_join(shots, 3, 9)
        both_index = next(i for i, s in enumerate(shots) if s["start"] == 2385)
        both = REALISM.source_join(shots, both_index, 9)
        self.assertEqual(before, {"first_frames": 0, "last_frames": 9})
        self.assertEqual(after, {"first_frames": 9, "last_frames": 0})
        self.assertEqual(both, {"first_frames": 9, "last_frames": 9})
        self.assertEqual(REALISM.source_weight(41, 42, before), 1)
        self.assertEqual(REALISM.source_weight(33, 42, before), 0)
        self.assertEqual(REALISM.source_weight(37, 42, before), 0.5)
        self.assertEqual(REALISM.source_weight(0, 90, after), 1)
        self.assertEqual(REALISM.source_weight(8, 90, after), 0)
        self.assertEqual(REALISM.source_join(shots, 4, 9), {"first_frames": 0, "last_frames": 0})
        self.assertEqual(REALISM.source_join(shots, 1, 0), {"first_frames": 0, "last_frames": 0})

    @unittest.skipUnless(shutil.which("ffmpeg") and shutil.which("ffprobe"), "FFmpeg required")
    def test_cli_roundtrip_retains_evidence_and_removes_only_padding(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            source, plan, result = root / "source.mov", root / "plan.json", root / "result.mov"
            subprocess.run(
                [
                    "ffmpeg",
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=64x36:rate=30:duration=90",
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
                    "-an",
                    str(source),
                ],
                check=True,
            )
            command = [sys.executable, str(Path(__file__).with_name("realism-edit.py"))]
            subprocess.run(
                command + ["plan", "--source", str(source), "--output", str(plan)], check=True
            )
            subprocess.run(command + ["prepare", str(plan)], check=True)
            manifest = json.loads(plan.read_text())
            short = root / "provider-short.mp4"
            subprocess.run(
                [
                    "ffmpeg",
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=red:size=64x36:rate=24:duration=1.416666667",
                    "-f",
                    "lavfi",
                    "-i",
                    "color=blue:size=64x36:rate=24:duration=2.583333333",
                    "-filter_complex",
                    "[0:v][1:v]concat=n=2:v=1:a=0[v]",
                    "-map",
                    "[v]",
                    "-frames:v",
                    "92",
                    "-c:v",
                    "libx264",
                    str(short),
                ],
                check=True,
            )
            for shot in manifest["shots"]:
                if shot["kind"] == "generated":
                    shot["accepted"] = True
                    shot["provider_output"] = f"references/{shot['id']}.mp4"
            manifest["shots"][1]["provider_output"] = str(short)
            manifest["shots"][3]["provider_output"] = str(short)
            plan.write_text(json.dumps(manifest))
            subprocess.run(command + ["assemble", str(plan), "--output", str(result)], check=True)
            info = REALISM.probe(result)
            self.assertEqual((info["frames"], info["fps"]), (2700, "30"))
            self.assertEqual((info["width"], info["height"]), (64, 36))
            receipt = json.loads(result.with_suffix(".json").read_text())
            self.assertEqual(receipt["shots"][1]["mapping"]["trimmed_tail_frames"], 78)
            self.assertEqual(receipt["shots"][1]["mapping"]["timestamp_scale"], "24/23")

            def pixels(path, frame):
                return subprocess.check_output(
                    [
                        "ffmpeg",
                        "-v",
                        "error",
                        "-i",
                        str(path),
                        "-vf",
                        f"select=eq(n\\,{frame})",
                        "-frames:v",
                        "1",
                        "-f",
                        "rawvideo",
                        "-pix_fmt",
                        "rgb24",
                        "pipe:1",
                    ]
                )

            reference = root / "references/shot-0138-0180.mp4"
            last_motion, tail_hold = pixels(reference, 41), pixels(reference, 119)
            self.assertLess(
                sum(abs(a - b) for a, b in zip(last_motion, tail_hold)) / len(last_motion), 1
            )
            last_short = pixels(result, 170)
            self.assertGreater(sum(last_short[0::3]) / (64 * 36), 240)
            self.assertLess(sum(last_short[2::3]) / (64 * 36), 10)
            for endpoint in (179, 480):
                original, joined = pixels(source, endpoint), pixels(result, endpoint)
                self.assertLess(
                    sum(abs(a - b) for a, b in zip(original, joined)) / len(original), 3
                )
            original, retained = pixels(source, 200), pixels(result, 200)
            self.assertLess(sum(abs(a - b) for a, b in zip(original, retained)) / len(original), 3)
            before = REALISM.sha256(result)
            rerun = subprocess.run(
                command + ["assemble", str(plan), "--output", str(result)],
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(rerun.returncode, 0)
            self.assertEqual(REALISM.sha256(result), before)


if __name__ == "__main__":
    unittest.main()
