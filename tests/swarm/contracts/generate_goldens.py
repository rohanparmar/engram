"""Explicit development-only regeneration of synthetic cross-language vectors."""

from __future__ import annotations

import base64
import hashlib
import hmac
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
    initial = [
        ("navigate-intent", "intent", wire.WorkerIntent, intent),
        ("accepted-receipt", "receipt", wire.IntentReceipt, receipt),
        ("denied-receipt", "receipt", wire.IntentReceipt, denied),
        ("bounded-command", "command", wire.SkillCommand, command),
        ("odometry-observation", "observation", wire.RobotObservation, observation),
    ]
    history = {
        "schemaVersion": "swarm-mission-history-v1",
        "scope": scope,
        "actorId": identifier(10),
        "coordinatorGeneration": "1",
        "requestSha256": blob(3),
    }
    created = {
        **history,
        "idempotencyKey": "create-mission-001",
        "missionSequence": "1",
        "created": {
            "goalSha256": blob(3),
            "designSha256": blob(3),
            "sceneSha256": blob(3),
            "profileSha256": blob(3),
            "operatorActorId": identifier(10),
            "supervisorActorId": identifier(11),
            "tasks": [{"taskName": "move-first", "resources": ["zone.staging-a"]}],
            "robotIds": [identifier(2)],
            "evidenceClass": "SIMULATED",
        },
    }
    assigned = {
        **history,
        "idempotencyKey": "assign-move-001",
        "missionSequence": "9007199254740993",
        "assigned": {
            "taskName": "move-first",
            "robotId": identifier(2),
            "previousTaskRevision": "9007199254740992",
            "previousRobotRevision": "7",
            "assignmentFence": "9007199254740994",
            "resources": ["robot.C1", "task.move-first", "zone.staging-a"],
        },
    }
    replaced = {
        **history,
        "coordinatorGeneration": "2",
        "missionSequence": "3",
        "idempotencyKey": "replace-supervisor-001",
        "supervisorReplaced": {"supervisorActorId": identifier(12), "previousGeneration": "1"},
    }
    presentation = {
        "schemaVersion": "engram.swarm-demo/presentation.v1",
        "scope": scope,
        "time": observation["sampleTime"],
        "mode": "RUN_MODE_DETERMINISTIC",
        "sceneSha256": blob(3),
        "cursor": "9007199254740993",
        "bodies": [{"bodyName": "C1/base", "pose": {"xM": 1.25, "zM": 0.2, "qw": 1}}],
        "missionPhase": "MISSION_PHASE_RUNNING",
        "simulatedBodyCount": 7,
        "activeRobotCount": 6,
        "parkedRobotCount": 1,
        "logicalAgentCount": 7,
        "sourceKind": "SOURCE_KIND_AUTHORED",
        "energyMultiplier": 1,
        "wearMultiplier": 1,
        "events": [
            {
                "cursor": "9007199254740993",
                "kind": "task.assigned",
                "summary": "Assignment accepted; execution pending.",
                "subjectName": "C1",
            }
        ],
    }
    profile = {
        "schemaVersion": "engram.swarm-demo/execution-profile.v1",
        "sceneSha256": blob(3),
        "physicsProfileSha256": blob(5),
        "driverActorId": identifier(40),
        "verifierActorId": identifier(41),
        "gatewayBootId": identifier(24),
        "runEpoch": "1",
        "authorityGrantId": identifier(42),
        "authorityEpoch": "9007199254740993",
        "maxLeaseDurationNs": "30000000000",
        "workers": [
            {"actorId": identifier(43), "robotId": identifier(2), "sensorActorId": identifier(44)}
        ],
        "skills": [
            {
                "taskName": "move-first",
                "robotId": identifier(2),
                "request": skill,
                "procedure": {
                    "procedureId": identifier(45),
                    "version": "simulation-v1",
                    "goal": "Measured arrival in the accepted named zone.",
                    "contentHash": blob(8),
                },
                "procedureSha256": blob(8),
                "bindingSha256": blob(4),
                "manifestVersion": "simulation-v1",
                "manifestActivationGeneration": "9007199254740993",
                "manifestSha256": blob(9),
                "maxDurationTicks": "15000",
                "maxSpeedMS": 0.4,
                "targetPose": {"xM": 1.25, "zM": 0.15, "qw": 1},
            }
        ],
        "verification": {
            "verifierProfileSha256": blob(10),
            "positionToleranceM": 0.06,
            "headingToleranceRad": 0.06,
            "stoppedSpeedMS": 0.025,
            "stoppedYawRateRadS": 0.06,
            "stoppedDurationTicks": "100",
            "maxObservationAgeTicks": "20",
            "maxPositionUncertaintyM": 0.01,
        },
    }
    execution = {
        **history,
        "schemaVersion": "swarm-mission-execution-v1",
        "missionSequence": "9007199254740993",
    }
    requested = {
        "intent": intent,
        "proposal": {
            "actionProposalId": identifier(50),
            "robotId": identifier(2),
            "taskId": identifier(51),
            "skill": {
                "skillInvocationId": identifier(52),
                "procedureId": identifier(45),
                "procedureVersion": "simulation-v1",
                "skillName": "navigate",
            },
        },
        "decision": {
            "decisionId": identifier(21),
            "actionProposalId": identifier(50),
            "policyResult": "EVALUATION_RESULT_DENY",
            "authorityResult": "EVALUATION_RESULT_DENY",
            "memtrustResult": "EVALUATION_RESULT_ABSTAIN",
            "finalDecision": "DECISION_DENY",
            "reasonCodes": ["SYNTHETIC_WIRE_DENIAL"],
            "riskGroup": "RISK_GROUP_LOW",
            "riskBudget": 1,
            "riskUpperBound": 1,
            "authorityEpoch": "9007199254740993",
        },
        "input": {
            "executionProfileSha256": blob(11),
            "authenticatedActorId": identifier(43),
            "taskName": "move-first",
            "taskRevision": "9007199254740993",
            "robotRevision": "7",
            "assignmentFence": "7",
            "resourceFences": [{"resourceName": "robot.C1", "fence": "7"}],
            "manifestActivationGeneration": "9007199254740993",
            "manifestSha256": blob(9),
            "authorityGrantId": identifier(42),
            "authorityEpoch": "9007199254740993",
            "gatewayMonotonicNs": "9007199254740993",
            "expiresMonotonicNs": "9007229254740993",
            "policyLogicVersion": "synthetic-wire-only-v1",
            "currentStateSha256": blob(12),
            "runTick": "9007199254740993",
        },
        "decisionInputBlake3": blob(13),
    }
    reported = {
        "report": {
            "schemaVersion": "engram.swarm-demo/adapter-report.v1",
            "executionId": identifier(20),
            "gatewayBootId": identifier(24),
            "time": observation["sampleTime"],
            "reportCursor": "9007199254740993",
            "phase": "ADAPTER_PHASE_UNKNOWN",
        },
        "reportEventId": identifier(53),
    }
    report_with_clock = {
        **reported["report"],
        "producedAt": "2026-09-16T22:20:00.123456789Z",
        "producedMonotonicNs": "9007199254740993",
    }
    # These opaque policy/request bytes exercise transport, not Cedar acceptance.
    policy_document = {
        "schemaVersion": "engram.swarm-demo/cedar-policy.v1",
        "policyEpoch": "9007199254740993",
        "executionProfileSha256": blob(11),
        "cedarSchemaJson": base64.b64encode(b'{"synthetic_wire_only":true}').decode(),
        "cedarPolicyText": "forbid(principal, action, resource);\n",
        "engineVersion": "cedar-policy/4.12.0",
        "contextMappingVersion": "engram-simulation-cedar-context-v1",
        "policyName": "synthetic-wire-only",
        "policyVersion": "1",
    }
    policy_bytes = json_format.ParseDict(
        policy_document, wire.SimulationCedarPolicy()
    ).SerializeToString(deterministic=True)
    request_bytes = b'{"context":{"synthetic_wire_only":true}}'
    policy_evaluation = {
        "policyEpoch": policy_document["policyEpoch"],
        "policyBundleSha256": base64.b64encode(hashlib.sha256(policy_bytes).digest()).decode(),
        "requestJson": base64.b64encode(request_bytes).decode(),
        "requestSha256": base64.b64encode(hashlib.sha256(request_bytes).digest()).decode(),
        "result": "EVALUATION_RESULT_DENY",
        "reasonPolicyIds": ["policy0"],
    }
    verified = {
        "verification": {
            "verificationId": identifier(54),
            "executionId": identifier(20),
            "verdict": "EFFECT_VERDICT_UNKNOWN",
            "predicate": "bounded-arrival-v1",
            "verifierProfileSha256": blob(10),
            "observationIds": [identifier(25)],
            "evidenceSha256": [blob(6)],
            "taskRevision": "9007199254740993",
        },
        "outcome": {
            "actionOutcomeId": identifier(55),
            "actionProposalId": identifier(50),
            "authorizationDecisionId": identifier(21),
            "status": "ACTION_OUTCOME_STATUS_OUTCOME_UNKNOWN",
            "failureCodes": ["SYNTHETIC_WIRE_UNKNOWN"],
        },
        "outcomeEventId": identifier(56),
        "observationEventIds": [identifier(57)],
    }
    frames = [
        (
            "hello",
            {
                "schemaVersion": "engram.swarm-demo/gateway.v1",
                "credentialName": "driver",
                "sequence": "1",
                "requestId": identifier(60),
                "hello": {"clientNonce": blob(30)},
            },
        ),
    ]
    session = {
        "schemaVersion": "engram.swarm-demo/gateway.v1",
        "credentialName": "driver",
        "sequence": "9007199254740993",
        "requestId": identifier(61),
        "gatewayBootId": identifier(24),
        "sessionNonce": blob(31),
    }
    frames.extend(
        [
            (
                "hello-reply",
                {
                    **session,
                    "sequence": "1",
                    "requestId": identifier(60),
                    "reply": {
                        "gatewayMonotonicNs": "9007199254740993",
                        "hello": {
                            "clientNonce": blob(30),
                            "adapterId": "engram-sim/mujoco-swarm-v1",
                            "initialized": True,
                            "configurationSha256": blob(32),
                        },
                    },
                },
            ),
            ("grant", {**session, "credentialName": "operator", "grant": {"command": command}}),
            ("execute", {**session, "execute": command}),
            (
                "revoke",
                {
                    **session,
                    "credentialName": "operator",
                    "revoke": {"leaseIds": [identifier(23)], "reason": "authority_revoked"},
                },
            ),
            (
                "observations",
                {
                    **session,
                    "reply": {
                        "gatewayMonotonicNs": "9007199254740993",
                        "observations": {"observations": [observation]},
                    },
                },
            ),
            (
                "report-clock",
                {
                    **session,
                    "reply": {
                        "gatewayMonotonicNs": "9007199254740994",
                        "reports": {"reports": [report_with_clock]},
                    },
                },
            ),
            (
                "current-status-fault",
                {
                    **session,
                    "reply": {
                        "gatewayMonotonicNs": "9007199254740995",
                        "ack": {},
                        "status": {
                            "time": observation["sampleTime"],
                            "dispatchFault": True,
                            "configurationSha256": blob(32),
                        },
                    },
                },
            ),
        ]
    )
    gateway_vectors = []
    for name, document in frames:
        frame = json_format.ParseDict(document, wire.GatewayFrame())
        preimage = b"engram.swarm-demo/gateway.v1\0" + frame.SerializeToString(deterministic=True)
        tag = hmac.digest(bytes([42]) * 32, preimage, "sha256")  # Public synthetic vector key.
        gateway_vectors.append(
            (
                "gateway-" + name,
                "gateway",
                wire.GatewayFrame,
                {**document, "authenticationTag": base64.b64encode(tag).decode()},
            )
        )
    return (
        initial
        + [
            (
                "cedar-policy-configured",
                "execution",
                wire.MissionExecutionEvent,
                {
                    **execution,
                    "idempotencyKey": "cedar-policy-configured",
                    "policyConfigured": policy_document,
                },
            ),
            (
                "execution-policy-evaluated",
                "execution",
                wire.MissionExecutionEvent,
                {
                    **execution,
                    "idempotencyKey": "execution-policy-evaluated",
                    "requested": {
                        **requested,
                        "input": {**requested["input"], "policyEvaluation": policy_evaluation},
                    },
                },
            ),
            (
                "execution-report-clock",
                "execution",
                wire.MissionExecutionEvent,
                {
                    **execution,
                    "idempotencyKey": "execution-report-clock",
                    "reported": {**reported, "report": report_with_clock},
                },
            ),
            ("mission-created", "history", wire.MissionHistoryEvent, created),
            ("task-assigned", "history", wire.MissionHistoryEvent, assigned),
            ("supervisor-replaced", "history", wire.MissionHistoryEvent, replaced),
            ("presentation-snapshot", "presentation", wire.PresentationSnapshot, presentation),
            (
                "presentation-config",
                "presentation",
                wire.PresentationSnapshot,
                {
                    **presentation,
                    "configurationSha256": blob(14),
                    "presentationSequence": "9007199254740993",
                },
            ),
            (
                "odometry-yaw-rate",
                "observation",
                wire.RobotObservation,
                {**observation, "odometry": {**observation["odometry"], "yawRateRadS": 0.003}},
            ),
            *[
                (
                    "execution-" + name,
                    "execution",
                    wire.MissionExecutionEvent,
                    {**execution, "idempotencyKey": "execution-" + name, name: value},
                )
                for name, value in [
                    ("configured", profile),
                    ("requested", requested),
                    ("reported", reported),
                    ("verified", verified),
                ]
            ],
        ]
        + gateway_vectors
        + context_vectors(scope, intent, receipt)
    )


def context_vectors(scope, intent, receipt):
    summary = {
        "decision": {
            "proposalId": identifier(30),
            "decisionId": identifier(21),
            "executionId": identifier(20),
            "finalDecision": "DECISION_USE",
        },
        "commandDelivery": "COMMAND_DELIVERY_STATE_ACKNOWLEDGED",
        "latestOutcome": {
            "outcomeId": identifier(31),
            "verificationId": identifier(32),
            "status": "ACTION_OUTCOME_STATUS_OUTCOME_UNKNOWN",
            "verdict": "EFFECT_VERDICT_UNKNOWN",
            "taskRevision": "9007199254740993",
            "observationIds": [identifier(25)],
        },
    }
    context = {
        "schemaVersion": "engram.swarm-demo/context.v1",
        "scope": scope,
        "goalSha256": blob(1),
        "designSha256": blob(2),
        "sceneSha256": blob(3),
        "profileSha256": blob(4),
        "missionSequence": "9007199254740993",
        "coordinatorGeneration": "1",
        "evidenceClass": "SIMULATED",
        "tasks": [
            {
                "taskName": "move-first",
                "state": "TASK_STATE_OUTCOME_UNKNOWN",
                "taskRevision": "9007199254740993",
                "assignedRobotId": identifier(2),
                "skills": [
                    {
                        "robotId": identifier(2),
                        "robotRevision": "7",
                        "request": intent["skill"]["request"],
                    }
                ],
                "resources": [{"resourceName": "zone.staging-a", "heldByTask": True}],
                "latestExecution": summary,
            }
        ],
        "nextTaskName": "move-first",
        "hasMore": True,
    }
    result = {
        "schemaVersion": "engram.swarm-demo/result.v1",
        "scope": scope,
        "missionSequence": "9007199254740993",
        "originalReceipt": receipt,
        "summary": summary,
        "history": [
            {
                "missionSequence": "9007199254740993",
                "eventId": identifier(33),
                "outcome": summary["latestOutcome"],
            }
        ],
        "nextAfterMissionSequence": "9007199254740993",
        "found": True,
        "originalIntent": intent,
    }
    return [
        (
            "mission-context-query",
            "context-query",
            wire.MissionContextRequest,
            {
                "missionId": identifier(1),
                "maxTasks": 1,
                "maxResponseBytes": 8192,
                "expectedMissionSequence": "9007199254740993",
            },
        ),
        ("mission-context-unknown", "context", wire.MissionContext, context),
        (
            "mission-result-key-query",
            "result-query",
            wire.MissionResultRequest,
            {"missionId": identifier(1), "idempotencyKey": intent["idempotencyKey"], "maxItems": 1},
        ),
        (
            "mission-result-execution-query",
            "result-query",
            wire.MissionResultRequest,
            {
                "missionId": identifier(1),
                "executionId": identifier(20),
                "afterMissionSequence": "9007199254740992",
            },
        ),
        ("mission-result-unknown", "result", wire.MissionResult, result),
        (
            "mission-result-absent",
            "result",
            wire.MissionResult,
            {
                "schemaVersion": "engram.swarm-demo/result.v1",
                "scope": scope,
                "missionSequence": "1",
            },
        ),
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
