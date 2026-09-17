"""Request and response goldens through four actual generated runtimes."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import unittest

from google.protobuf import json_format

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402

MESSAGES = {
    "intent": wire.WorkerIntent,
    "receipt": wire.IntentReceipt,
    "command": wire.SkillCommand,
    "observation": wire.RobotObservation,
    "history": wire.MissionHistoryEvent,
    "presentation": wire.PresentationSnapshot,
    "execution": wire.MissionExecutionEvent,
    "gateway": wire.GatewayFrame,
    "context-query": wire.MissionContextRequest,
    "context": wire.MissionContext,
    "result-query": wire.MissionResultRequest,
    "result": wire.MissionResult,
}


class InstalledWireRoundtrips(unittest.TestCase):
    def test_request_and_response_goldens_across_all_four_languages(self):
        directory = ROOT / "tests/swarm/contracts/goldens"
        fixture = json.loads((directory / "cases.json").read_text())
        self.assertEqual(fixture["schema"], "engram.swarm-demo/wire-goldens.v1")
        self.assertEqual({case["kind"] for case in fixture["cases"]}, set(MESSAGES))
        rust = Path(
            os.environ.get(
                "ENGRAM_SWARM_RUST_WIRE", ROOT / ".cache/swarm-cargo-target/debug/swarm_wire"
            )
        )
        cpp = Path(
            os.environ.get(
                "ENGRAM_SWARM_CPP_WIRE",
                ROOT / ".cache/swarm-cpp-build/tests/conformance/cpp/engram_swarm_wire",
            )
        )
        commands = {
            "rust": [str(rust)],
            "cpp": [str(cpp)],
            "typescript": ["node", "--import", "tsx", "src/swarm_wire.ts"],
        }
        for case in fixture["cases"]:
            with self.subTest(case=case["name"]):
                cls = MESSAGES[case["kind"]]
                expected = json_format.ParseDict(case["json"], cls())
                encoded = (directory / (case["name"] + ".pb")).read_bytes()
                self.assertEqual(hashlib.sha256(encoded).hexdigest(), case["sha256"])
                self.assertEqual(expected.SerializeToString(deterministic=True), encoded)
                self.assertEqual(cls.FromString(encoded), expected)
                for language, command in commands.items():
                    with self.subTest(language=language):
                        result = subprocess.run(
                            [*command, case["kind"]],
                            input=encoded,
                            capture_output=True,
                            timeout=30,
                            cwd=ROOT / "tests/conformance/typescript"
                            if language == "typescript"
                            else ROOT,
                            check=False,
                        )
                        self.assertEqual(
                            result.returncode, 0, result.stderr.decode(errors="replace")
                        )
                        self.assertEqual(result.stdout, encoded)
                        self.assertEqual(cls.FromString(result.stdout), expected)


if __name__ == "__main__":
    unittest.main()
