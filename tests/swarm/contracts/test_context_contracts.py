"""Public read contracts retain uncertainty and exact large history cursors."""

from pathlib import Path
import sys
import unittest

from google.protobuf import json_format
from jsonschema import Draft202012Validator
import yaml

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402
from engram.v1 import authorization_pb2 as canonical  # noqa: E402


class ContextContracts(unittest.TestCase):
    def validator(self, name):
        document = yaml.safe_load((ROOT / "api/swarm-demo-v1.openapi.yaml").read_text())
        return Draft202012Validator(
            {"$ref": "#/components/schemas/" + name, "components": document["components"]}
        )

    def test_unknown_outcome_remains_distinct_from_acknowledged_delivery(self):
        result = wire.MissionResult(
            schema_version="engram.swarm-demo/result.v1",
            mission_sequence=9007199254740993,
            found=True,
        )
        result.summary.command_delivery = wire.COMMAND_DELIVERY_STATE_ACKNOWLEDGED
        result.summary.latest_outcome.status = canonical.ACTION_OUTCOME_STATUS_OUTCOME_UNKNOWN
        result.summary.latest_outcome.verdict = wire.EFFECT_VERDICT_UNKNOWN
        document = json_format.MessageToDict(result)
        self.assertEqual(document["missionSequence"], "9007199254740993")
        self.assertEqual(
            document["summary"]["latestOutcome"]["status"],
            "ACTION_OUTCOME_STATUS_OUTCOME_UNKNOWN",
        )
        encoded = result.SerializeToString(deterministic=True)
        self.assertEqual(wire.MissionResult.FromString(encoded), result)
        self.assertFalse(result.HasField("original_intent"))

    def test_context_query_bounds_and_server_identity_are_closed(self):
        validator = self.validator("MissionContextRequest")
        request = {
            "missionId": "AZAAAAAAcACAAAAAAAAAAQ==",
            "maxTasks": 32,
            "maxResponseBytes": 8192,
        }
        validator.validate(request)
        for change in (
            {"maxTasks": 33},
            {"maxResponseBytes": 4095},
            {"maxResponseBytes": 65537},
            {"actorId": request["missionId"]},
            {"scope": {}},
            {"policyConfigured": {}},
            {"passed": True},
        ):
            with self.subTest(change=change):
                self.assertTrue(list(validator.iter_errors({**request, **change})))

    def test_result_query_requires_one_original_selector(self):
        validator = self.validator("MissionResultRequest")
        request = {"missionId": "AZAAAAAAcACAAAAAAAAAAQ==", "idempotencyKey": "original-call"}
        validator.validate(request)
        self.assertTrue(list(validator.iter_errors({"missionId": request["missionId"]})))
        self.assertTrue(
            list(validator.iter_errors({**request, "executionId": request["missionId"]}))
        )
        self.assertTrue(list(validator.iter_errors({**request, "maxItems": 65})))
        self.assertTrue(list(validator.iter_errors({**request, "originalIntent": {}})))


if __name__ == "__main__":
    unittest.main()
