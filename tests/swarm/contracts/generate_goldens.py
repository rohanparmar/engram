"""Explicit development-only regeneration of synthetic cross-language vectors."""

from __future__ import annotations

import base64
import hashlib
import json
from pathlib import Path
import sys
from uuid import UUID

from google.protobuf import json_format

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "gen/python"))
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402


def identifier(number):
    return base64.b64encode(UUID(f"01900000-0000-7000-8000-{number:012x}").bytes).decode()


def blob(byte):
    return base64.b64encode(bytes([byte]) * 32).decode()


def vectors():
    revisions = [
        {"aggregate": "task.move-first", "revision": "9007199254740993"},
        {"aggregate": "robot.01900000-0000-7000-8000-000000000002", "revision": "7"},
    ]
    scope = {
        "tenantId": identifier(10),
        "siteId": identifier(11),
        "missionId": identifier(1),
        "runId": identifier(12),
        "purpose": "swarm-demo",
    }
    skill = {"navigate": {"destinationZone": "staging-a"}}
    intent = {
        "schemaVersion": "engram.swarm-demo/intent.v1",
        "missionId": identifier(1),
        "idempotencyKey": "navigate-first-001",
        "expectedRevisions": revisions,
        "skill": {"taskName": "move-first", "robotId": identifier(2), "request": skill},
    }
    receipt = {
        "idempotencyKey": intent["idempotencyKey"],
        "intentSha256": blob(1),
        "missionId": identifier(1),
        "revisions": revisions,
        "eventCursor": "9007199254740994",
        "executionId": identifier(20),
        "decisionId": identifier(21),
    }
    denied = {
        "idempotencyKey": "navigate-denied-001",
        "intentSha256": blob(2),
        "missionId": identifier(1),
        "error": {
            "code": "ERROR_CODE_SCOPE_DENIED",
            "correlationId": identifier(22),
            "reason": "role_not_permitted",
        },
    }
    command = {
        "schemaVersion": "engram.swarm-demo/command.v1",
        "scope": scope,
        "executionId": identifier(20),
        "decisionId": identifier(21),
        "robotId": identifier(2),
        "runEpoch": "1",
        "sceneSha256": blob(3),
        "bindingSha256": blob(4),
        "intentSha256": blob(1),
        "lease": {
            "leaseId": identifier(23),
            "gatewayBootId": identifier(24),
            "coordinatorGeneration": "1",
            "assignmentFence": "7",
            "policyEpoch": "1",
            "expiresMonotonicNs": "9007199254740995",
            "durationNs": "30000000000",
            "resources": ["robot.C1", "zone.staging-a"],
        },
        "request": skill,
        "maxDurationTicks": "15000",
        "maxSpeedMS": 0.4,
        "evidenceClass": "SIMULATED",
    }
    observation = {
        "schemaVersion": "engram.swarm-demo/observation.v1",
        "scope": scope,
        "observationId": identifier(25),
        "executionId": identifier(20),
        "robotId": identifier(2),
        "sensorName": "odometry",
        "sampleTime": {
            "runId": identifier(12),
            "epoch": "1",
            "tick": "14999",
            "dtNumerator": 1,
            "dtDenominator": 500,
        },
        "sourceProfileSha256": blob(5),
        "available": True,
        "validForTicks": "20",
        "evidenceSha256": blob(6),
        "evidenceClass": "SIMULATED",
        "odometry": {
            "pose": {"xM": 1.25, "yM": -0.125, "zM": 0.15, "qw": 1},
            "speedMS": 0.0000001,
            "positionUncertaintyM": 0.001,
        },
    }
    return [
        ("navigate-intent", "intent", wire.WorkerIntent, intent),
        ("accepted-receipt", "receipt", wire.IntentReceipt, receipt),
        ("denied-receipt", "receipt", wire.IntentReceipt, denied),
        ("bounded-command", "command", wire.SkillCommand, command),
        ("odometry-observation", "observation", wire.RobotObservation, observation),
    ]


def main():
    if sys.argv[1:] != ["--write"]:
        raise SystemExit("explicit --write required; this is not a runtime command")
    directory = ROOT / "tests/swarm/contracts/goldens"
    directory.mkdir(parents=True, exist_ok=True)
    cases = []
    for name, kind, cls, document in vectors():
        payload = json_format.ParseDict(document, cls()).SerializeToString(deterministic=True)
        (directory / (name + ".pb")).write_bytes(payload)
        cases.append(
            {
                "name": name,
                "kind": kind,
                "json": document,
                "sha256": hashlib.sha256(payload).hexdigest(),
            }
        )
    (directory / "cases.json").write_text(
        json.dumps(
            {"schema": "engram.swarm-demo/wire-goldens.v1", "synthetic": True, "cases": cases},
            indent=2,
        )
        + "\n"
    )


if __name__ == "__main__":
    main()
