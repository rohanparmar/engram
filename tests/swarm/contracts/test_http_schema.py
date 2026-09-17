"""HTTP document uses closed models generated from the canonical descriptor."""

import json
from pathlib import Path
import subprocess
import sys
import unittest

from jsonschema import Draft202012Validator
import yaml

ROOT = Path(__file__).resolve().parents[3]


class HttpSchemaTests(unittest.TestCase):
    def test_report_clock_uses_timestamp_json_and_requires_positive_monotonic_time(self):
        document = yaml.safe_load((ROOT / "api/swarm-demo-v1.openapi.yaml").read_text())
        fixture = json.loads((ROOT / "tests/swarm/contracts/goldens/cases.json").read_text())
        current = next(
            case["json"]["reported"]["report"]
            for case in fixture["cases"]
            if case["name"] == "execution-reported"
        )
        current = {
            **current,
            "producedAt": "2026-09-16T22:20:00.123456789Z",
            "producedMonotonicNs": "9007199254740993",
        }
        validator = Draft202012Validator(
            {"$ref": "#/components/schemas/AdapterReport", "components": document["components"]}
        )
        validator.validate(current)
        for changed in [
            {key: value for key, value in current.items() if key != "producedAt"},
            {key: value for key, value in current.items() if key != "producedMonotonicNs"},
            {**current, "producedAt": {}},
            {**current, "producedMonotonicNs": "0"},
        ]:
            with self.subTest(changed=changed):
                self.assertTrue(list(validator.iter_errors(changed)))

    def test_current_presentation_requires_config_hash_and_positive_session_sequence(self):
        document = yaml.safe_load((ROOT / "api/swarm-demo-v1.openapi.yaml").read_text())
        fixture = json.loads((ROOT / "tests/swarm/contracts/goldens/cases.json").read_text())
        current = next(
            case["json"] for case in fixture["cases"] if case["name"] == "presentation-config"
        )
        validator = Draft202012Validator(
            {
                "$ref": "#/components/schemas/PresentationSnapshot",
                "components": document["components"],
            }
        )
        validator.validate(current)
        mutations = [
            {key: value for key, value in current.items() if key != "configurationSha256"},
            {key: value for key, value in current.items() if key != "presentationSequence"},
            {**current, "configurationSha256": "YQ=="},
            {**current, "presentationSequence": "0"},
        ]
        for changed in mutations:
            with self.subTest(changed=changed):
                self.assertTrue(list(validator.iter_errors(changed)))

    def test_generated_document_is_current_and_closed(self):
        document = yaml.safe_load((ROOT / "api/swarm-demo-v1.openapi.yaml").read_text())
        subprocess.run(
            [sys.executable, str(ROOT / "tools/swarm/generate_http.py"), "--check"],
            check=True,
            capture_output=True,
        )
        self.assertEqual(document["openapi"], "3.1.0")
        fixture = json.loads((ROOT / "tests/swarm/contracts/goldens/cases.json").read_text())
        message_names = {
            "intent": "WorkerIntent",
            "receipt": "IntentReceipt",
            "command": "SkillCommand",
            "observation": "RobotObservation",
            "history": "MissionHistoryEvent",
            "presentation": "PresentationSnapshot",
            "context-query": "MissionContextRequest",
            "context": "MissionContext",
            "result-query": "MissionResultRequest",
            "result": "MissionResult",
        }
        for case in fixture["cases"]:
            if case["kind"] == "gateway":
                self.assertFalse(
                    any(name.startswith("Gateway") for name in document["components"]["schemas"])
                )
                continue  # Private authenticated transport is not an HTTP/model input.
            if case["kind"] == "execution":
                self.assertNotIn("MissionExecutionEvent", document["components"]["schemas"])
                continue  # Native server history is not a model-facing HTTP body.
            name = message_names[case["kind"]]
            schema = {"$ref": f"#/components/schemas/{name}", "components": document["components"]}
            validator = Draft202012Validator(schema)
            with self.subTest(case=case["name"]):
                if case["name"] == "presentation-snapshot":
                    # Historical sequence25 wire remains decodable, but is not
                    # a current authenticated presentation-session response.
                    self.assertTrue(list(validator.iter_errors(case["json"])))
                    continue
                validator.validate(case["json"])
                forged = {**case["json"], "passed": True}
                self.assertTrue(list(validator.iter_errors(forged)))
        for name in document["components"]["schemas"]:
            self.assertFalse(document["components"]["schemas"][name]["additionalProperties"])


if __name__ == "__main__":
    unittest.main()
