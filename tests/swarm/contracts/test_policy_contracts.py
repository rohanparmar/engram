"""Cedar policy facts and evaluated receipts stay on the trusted server seam."""

import hashlib
import json
from pathlib import Path
import sys
import unittest

import yaml

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402
from engram.v1 import authorization_pb2 as canonical  # noqa: E402
from engram_swarm.contracts import ContractError, decode_intent_json  # noqa: E402


class PolicyContracts(unittest.TestCase):
    def test_policy_fact_and_evaluation_preserve_original_bytes_and_large_epoch(self):
        policy = wire.SimulationCedarPolicy(
            schema_version="engram.swarm-demo/cedar-policy.v1",
            policy_epoch=9007199254740993,
            execution_profile_sha256=b"p" * 32,
            cedar_schema_json=b'{"synthetic_wire_only":true}',
            cedar_policy_text="forbid(principal, action, resource);\n",
            engine_version="cedar-policy/4.12.0",
            context_mapping_version="engram-simulation-cedar-context-v1",
            policy_name="synthetic-wire-only",
            policy_version="1",
        )
        event = wire.MissionExecutionEvent(policy_configured=policy)
        encoded = event.SerializeToString(deterministic=True)
        self.assertEqual(wire.MissionExecutionEvent.FromString(encoded), event)
        self.assertEqual(event.WhichOneof("operation"), "policy_configured")
        request = b'{"context":{"synthetic_wire_only":true}}'
        evaluation = wire.SimulationCedarEvaluation(
            policy_epoch=policy.policy_epoch,
            policy_bundle_sha256=hashlib.sha256(
                policy.SerializeToString(deterministic=True)
            ).digest(),
            request_json=request,
            request_sha256=hashlib.sha256(request).digest(),
            result=canonical.EVALUATION_RESULT_DENY,
            reason_policy_ids=["policy0"],
        )
        event.requested.input.policy_evaluation.CopyFrom(evaluation)
        self.assertEqual(event.WhichOneof("operation"), "requested")
        self.assertFalse(event.HasField("policy_configured"))
        decoded = wire.MissionExecutionEvent.FromString(event.SerializeToString())
        self.assertEqual(decoded.requested.input.policy_evaluation, evaluation)

    def test_model_cannot_supply_policy_or_an_evaluated_allow(self):
        fixture = json.loads((ROOT / "tests/swarm/contracts/goldens/cases.json").read_text())
        intent = next(c["json"] for c in fixture["cases"] if c["name"] == "navigate-intent")
        for field in ("policyConfigured", "policyEvaluation"):
            with self.subTest(field=field), self.assertRaises(ContractError):
                decode_intent_json(json.dumps({**intent, field: {"result": "ALLOW"}}).encode())

    def test_policy_messages_have_no_public_http_input(self):
        schemas = yaml.safe_load((ROOT / "api/swarm-demo-v1.openapi.yaml").read_text())[
            "components"
        ]["schemas"]
        for name in ("SimulationCedarPolicy", "SimulationCedarEvaluation"):
            self.assertIn(name, wire.DESCRIPTOR.message_types_by_name)
            self.assertNotIn(name, schemas)


if __name__ == "__main__":
    unittest.main()
