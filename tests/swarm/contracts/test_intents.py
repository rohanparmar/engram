"""Model proposals are decoded through the same closed interface as the gateway."""

from __future__ import annotations

import json
import pathlib
import sys
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "python"), str(ROOT / "gen/python")]

from engram_swarm.contracts import ContractError, decode_intent_json, decode_intent_wire  # noqa: E402


MISSION = "AZAAAAAAcACAAAAAAAAAAQ=="
ROBOT = "AZAAAAAAcACAAAAAAAAAAg=="


def proposal():
    return {
        "schemaVersion": "engram.swarm-demo/intent.v1",
        "missionId": MISSION,
        "idempotencyKey": "navigate-first-001",
        "expectedRevisions": [
            {"aggregate": "task.move-first", "revision": "0"},
            {"aggregate": "robot.01900000-0000-7000-8000-000000000002", "revision": "0"},
        ],
        "skill": {
            "taskName": "move-first",
            "robotId": ROBOT,
            "request": {"navigate": {"destinationZone": "staging-a"}},
        },
    }


class IntentAdmissionTests(unittest.TestCase):
    def test_navigate_roundtrips_without_gaining_authority(self):
        intent = decode_intent_json(json.dumps(proposal()).encode())
        result = decode_intent_wire(intent.SerializeToString(deterministic=True))
        self.assertEqual(result.skill.request.navigate.destination_zone, "staging-a")
        self.assertEqual(result.idempotency_key, "navigate-first-001")

    def test_model_cannot_smuggle_authority_state_or_success(self):
        for field in ("actorId", "lease", "authority", "pose", "battery", "health", "passed"):
            with self.subTest(field=field):
                payload = proposal()
                payload[field] = True
                with self.assertRaises(ContractError) as caught:
                    decode_intent_json(json.dumps(payload).encode())
                self.assertEqual(caught.exception.code, "INVALID_ARGUMENT")

    def test_unknown_wire_fields_and_duplicate_json_keys_fail_closed(self):
        wire = decode_intent_json(json.dumps(proposal()).encode()).SerializeToString()
        with self.assertRaises(ContractError):
            decode_intent_wire(wire + b"\xf8\x07\x01")
        # Duplicate singular fields cannot be silently merged or last-wins.
        with self.assertRaises(ContractError):
            decode_intent_wire(wire + b"\x1a\x12navigate-first-001")
        with self.assertRaises(ContractError):
            decode_intent_json(b'{"missionId":"first","missionId":"second"}')
        payload = proposal()
        payload["schema_version"] = payload["schemaVersion"]
        with self.assertRaises(ContractError):
            decode_intent_json(json.dumps(payload).encode())

    def test_revisions_cannot_omit_or_duplicate_control_aggregate(self):
        payload = proposal()
        payload["expectedRevisions"] = payload["expectedRevisions"][:1]
        with self.assertRaises(ContractError):
            decode_intent_json(json.dumps(payload).encode())
        payload = proposal()
        payload["expectedRevisions"].append(payload["expectedRevisions"][0])
        with self.assertRaises(ContractError):
            decode_intent_json(json.dumps(payload).encode())

    def test_invalid_uuid_empty_skill_and_oversize_fail_closed(self):
        for mutation in ("uuid", "skill", "version", "nonfinite"):
            payload = proposal()
            if mutation == "uuid":
                payload["missionId"] = "AAAA"
            elif mutation == "skill":
                payload["skill"]["request"] = {}
            elif mutation == "version":
                payload["schemaVersion"] = "unreleased-other-version"
            else:
                payload["expectedRevisions"][0]["revision"] = float("nan")
            with self.subTest(mutation=mutation), self.assertRaises(ContractError):
                decode_intent_json(json.dumps(payload).encode())

    def test_canonical_json_rejects_numeric_uint64_and_unpadded_identity(self):
        payload = proposal()
        payload["expectedRevisions"][0]["revision"] = 1
        with self.assertRaises(ContractError):
            decode_intent_json(json.dumps(payload).encode())
        payload = proposal()
        payload["missionId"] = payload["missionId"].rstrip("=")
        with self.assertRaises(ContractError):
            decode_intent_json(json.dumps(payload).encode())
        with self.assertRaises(ContractError):
            decode_intent_wire(b"x" * 1_048_577)


if __name__ == "__main__":
    unittest.main()
