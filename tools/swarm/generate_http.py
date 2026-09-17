#!/usr/bin/env python3
"""Generate initial G1 HTTP models from the canonical simulation descriptor."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "gen/python"))
from engram.demo.v1 import swarm_pb2 as wire  # noqa: E402

OUTPUT = ROOT / "api/swarm-demo-v1.openapi.yaml"
# These canonical server history/configuration records have no public HTTP
# request/response route. Their referenced EMP payloads remain native protobuf.
SERVER_ONLY_MESSAGES = {
    "MissionExecutionEvent",
    "SimulationWorkerBinding",
    "SimulationSkillBinding",
    "SimulationVerificationProfile",
    "SimulationExecutionProfile",
    "SimulationResourceFence",
    "SimulationDecisionSnapshot",
    "SimulationCedarPolicy",
    "SimulationCedarEvaluation",
    "SimulationExecutionRequested",
    "SimulationExecutionReported",
    "SimulationExecutionVerified",
}
REQUIRED = {
    "ConstructionPlanIntent": [
        "schemaVersion",
        "missionId",
        "idempotencyKey",
        "expectedRevision",
        "nodes",
    ],
    "ConstructionPlanNode": ["taskName", "dependsOn", "preferredWorkerNames"],
    "ConstructionPlanContextRequest": ["missionId"],
    "WorkerIntent": ["schemaVersion", "missionId", "idempotencyKey", "expectedRevisions"],
    "AggregateRevision": ["aggregate", "revision"],
    "AssignmentIntent": ["taskName", "robotId"],
    "SkillIntent": ["taskName", "robotId", "request"],
    "CancelIntent": ["executionId", "reason"],
    "Navigate": ["destinationZone"],
    "Park": ["parkingZone"],
    "Scope": ["tenantId", "siteId", "missionId", "runId", "purpose"],
    "AdapterReport": ["producedAt", "producedMonotonicNs"],
    "IntentReceipt": ["idempotencyKey", "intentSha256", "missionId"],
    "Error": ["code", "correlationId", "reason"],
    "MissionContextRequest": ["missionId"],
    "MissionResultRequest": ["missionId"],
    "MissionContext": [
        "schemaVersion",
        "scope",
        "goalSha256",
        "designSha256",
        "sceneSha256",
        "profileSha256",
        "missionSequence",
        "coordinatorGeneration",
        "evidenceClass",
    ],
    "MissionResult": ["schemaVersion", "scope", "missionSequence"],
    "MissionHistoryEvent": [
        "schemaVersion",
        "scope",
        "actorId",
        "coordinatorGeneration",
        "idempotencyKey",
        "requestSha256",
        "missionSequence",
    ],
    "PresentationSnapshot": [
        "schemaVersion",
        "scope",
        "time",
        "mode",
        "sceneSha256",
        "missionPhase",
        "sourceKind",
        "energyMultiplier",
        "wearMultiplier",
        "configurationSha256",
        "presentationSequence",
    ],
    "PresentationBody": ["bodyName", "pose"],
    "PresentationEvent": ["kind", "summary"],
}
VERSIONS = {
    "ConstructionPlanIntent": "engram.swarm-demo/construction-plan-intent.v1",
    "ConstructionPlanContext": "engram.swarm-demo/construction-plan-context.v1",
    "WorkerIntent": "engram.swarm-demo/intent.v1",
    "SkillCommand": "engram.swarm-demo/command.v1",
    "RobotObservation": "engram.swarm-demo/observation.v1",
    "MissionHistoryEvent": "swarm-mission-history-v1",
    "PresentationSnapshot": "engram.swarm-demo/presentation.v1",
    "MissionContext": "engram.swarm-demo/context.v1",
    "MissionResult": "engram.swarm-demo/result.v1",
}


def field_schema(field):
    if field.message_type and field.message_type.full_name == "google.protobuf.Timestamp":
        schema = {"type": "string", "format": "date-time"}
    elif field.message_type:
        schema = {"$ref": "#/components/schemas/" + field.message_type.name}
    elif field.enum_type:
        schema = {"type": "string", "enum": [value.name for value in field.enum_type.values]}
    elif field.type == field.TYPE_BYTES:
        schema = {
            "type": "string",
            "contentEncoding": "base64",
            "pattern": r"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$",
        }
    elif field.type == field.TYPE_STRING:
        schema = {"type": "string"}
    elif field.type == field.TYPE_BOOL:
        schema = {"type": "boolean"}
    elif field.type in {field.TYPE_UINT64, field.TYPE_FIXED64}:
        schema = {"type": "string", "pattern": r"^(0|[1-9][0-9]{0,19})$"}
    elif field.type in {field.TYPE_UINT32, field.TYPE_FIXED32}:
        schema = {"type": "integer", "minimum": 0, "maximum": 4294967295}
    elif field.type in {field.TYPE_DOUBLE, field.TYPE_FLOAT}:
        schema = {"type": "number"}
    else:
        raise ValueError("unsupported canonical field type: " + field.full_name)
    return {"type": "array", "items": schema} if field.is_repeated else schema


def message_schema(message):
    # Native-only lift is not installed canonical HTTP execution capability.
    fields = [
        field
        for field in message.fields
        if message.name != "SkillRequest" or field.name in {"navigate", "park"}
    ]
    properties = {field.json_name: field_schema(field) for field in fields}
    schema = {"type": "object", "additionalProperties": False, "properties": properties}
    if message.name in REQUIRED:
        schema["required"] = REQUIRED[message.name]
    if message.name in VERSIONS:
        properties["schemaVersion"] = {"const": VERSIONS[message.name]}
    if message.name == "PresentationSnapshot":
        properties["configurationSha256"]["pattern"] = r"^[A-Za-z0-9+/]{42}[AEIMQUYcgkosw048]=$"
        properties["presentationSequence"]["pattern"] = r"^[1-9][0-9]{0,19}$"
    if message.name == "AdapterReport":
        properties["producedMonotonicNs"]["pattern"] = r"^[1-9][0-9]{0,19}$"
    for oneof in message.oneofs:
        choices = [{"required": [field.json_name]} for field in oneof.fields if field in fields]
        if message.name == "RobotObservation":
            schema.update(
                {
                    "if": {"properties": {"available": {"const": True}}, "required": ["available"]},
                    "then": {"oneOf": choices},
                    "else": {"not": {"anyOf": choices}},
                }
            )
        else:
            schema["oneOf"] = choices
    if message.name == "WorkerIntent":
        properties["expectedRevisions"].update({"minItems": 1, "maxItems": 32})
    if message.name in {"MissionContextRequest", "MissionResultRequest"}:
        bound, maximum = (
            ("maxTasks", 32) if message.name == "MissionContextRequest" else ("maxItems", 64)
        )
        properties[bound] = {"type": "integer", "minimum": 0, "maximum": maximum}
        properties["maxResponseBytes"] = {
            "type": "integer",
            "anyOf": [{"const": 0}, {"minimum": 4096, "maximum": 65536}],
        }
    if message.name == "ConstructionPlanContextRequest":
        properties["maxNodes"] = {"type": "integer", "minimum": 0, "maximum": 32}
    if message.name == "MissionContext":
        properties["evidenceClass"] = {"const": "SIMULATED"}
    return schema


def document():
    paths = {}
    for suffix, operation, request_name, response_name in (
        (
            "plans/context",
            "plan_context",
            "ConstructionPlanContextRequest",
            "ConstructionPlanContext",
        ),
        ("context", "context", "MissionContextRequest", "MissionContext"),
        ("results", "result", "MissionResultRequest", "MissionResult"),
    ):
        request = wire.DESCRIPTOR.message_types_by_name[request_name]
        schema = message_schema(request)
        parameters = [
            {
                "in": "path",
                "name": "mission_id",
                "required": True,
                "schema": {"type": "string", "format": "uuid"},
            }
        ]
        parameters.extend(
            {
                "in": "query",
                "name": field.json_name,
                "required": False,
                "schema": schema["properties"][field.json_name],
            }
            for field in request.fields
            if field.name != "mission_id"
        )
        paths["/v0/swarm/missions/{mission_id}/" + suffix] = {
            "get": {
                "operationId": "swarm_" + operation,
                "description": "Current scoped owner projection. Identity and generation come only from the authenticated session. Results require exactly one original idempotencyKey or executionId. History cursors cover admitted events; command delivery is read fresh and never establishes a verified effect.",
                "parameters": parameters,
                "responses": {
                    "200": {
                        "description": "Bounded authorized read",
                        "content": {
                            "application/json": {
                                "schema": {"$ref": "#/components/schemas/" + response_name}
                            }
                        },
                    },
                    "default": {
                        "description": "Typed rejection",
                        "content": {
                            "application/json": {"schema": {"$ref": "#/components/schemas/Error"}}
                        },
                    },
                },
            }
        }
    for suffix, operation in (
        ("assignments:request", "assignment"),
        ("skills:request", "skill"),
        ("executions/{execution_id}:cancel", "cancel"),
    ):
        parameters = [
            {
                "in": "path",
                "name": "mission_id",
                "required": True,
                "schema": {"type": "string", "format": "uuid"},
            },
            {
                "in": "header",
                "name": "Idempotency-Key",
                "required": True,
                "schema": {"type": "string", "minLength": 1, "maxLength": 128},
            },
        ]
        if operation == "cancel":
            parameters.append(
                {
                    "in": "path",
                    "name": "execution_id",
                    "required": True,
                    "schema": {"type": "string", "format": "uuid"},
                }
            )
        paths["/v0/swarm/missions/{mission_id}/" + suffix] = {
            "post": {
                "operationId": "swarm_" + operation,
                "description": "Scoped SIMULATED proposal. Authenticated identity, current policy, revisions, idempotency and body/path correlation are rechecked by the owner before dispatch. A receipt never asserts an observed effect.",
                "parameters": parameters,
                "requestBody": {
                    "required": True,
                    "content": {
                        "application/json": {
                            "schema": {
                                "allOf": [
                                    {"$ref": "#/components/schemas/WorkerIntent"},
                                    {"required": [operation]},
                                ]
                            }
                        }
                    },
                },
                "responses": {
                    "202": {
                        "description": "Durably accepted or exact retained retry; execution may remain pending",
                        "content": {
                            "application/json": {
                                "schema": {"$ref": "#/components/schemas/IntentReceipt"}
                            }
                        },
                    },
                    "default": {
                        "description": "Typed rejection; no fabricated successful effect",
                        "content": {
                            "application/json": {"schema": {"$ref": "#/components/schemas/Error"}}
                        },
                    },
                },
            }
        }
    for suffix, operation, code, response_name in (
        ("plans:propose", "plan_propose", "200", "ConstructionPlanCandidate"),
        ("plans/{intent_sha256}:accept", "plan_accept", "202", "IntentReceipt"),
    ):
        parameters = [
            {
                "in": "path",
                "name": "mission_id",
                "required": True,
                "schema": {"type": "string", "format": "uuid"},
            },
            {
                "in": "header",
                "name": "Idempotency-Key",
                "required": True,
                "schema": {"type": "string", "minLength": 1, "maxLength": 128},
            },
        ]
        if operation == "plan_accept":
            parameters.append(
                {
                    "in": "path",
                    "name": "intent_sha256",
                    "required": True,
                    "schema": {"type": "string", "pattern": "^[0-9a-f]{64}$"},
                }
            )
        paths["/v0/swarm/missions/{mission_id}/" + suffix] = {
            "post": {
                "operationId": "swarm_" + operation,
                "description": "Supervisor same-goal plan. Preview is stateless; acceptance rechecks frozen catalogue, trusted qualification, active manifests and revision. The path digest is SHA256 of canonical protobuf intent bytes. A receipt grants no execution authority.",
                "parameters": parameters,
                "requestBody": {
                    "required": True,
                    "content": {
                        "application/json": {
                            "schema": {"$ref": "#/components/schemas/ConstructionPlanIntent"}
                        }
                    },
                },
                "responses": {
                    code: {
                        "description": "Qualified candidate or retained acceptance receipt",
                        "content": {
                            "application/json": {
                                "schema": {"$ref": "#/components/schemas/" + response_name}
                            }
                        },
                    },
                    "default": {
                        "description": "Typed rejection",
                        "content": {
                            "application/json": {"schema": {"$ref": "#/components/schemas/Error"}}
                        },
                    },
                },
            }
        }
    return {
        "openapi": "3.1.0",
        "info": {
            "title": "Engram opt-in SIMULATED swarm G1 interface",
            "version": "0.1.0-draft",
            "description": "Initial assignment/navigate/park/cancel boundary. This document is a candidate contract, not evidence of an implemented or qualified service.",
        },
        "x-generated-from": "proto/engram/demo/v1/swarm.proto",
        "x-generator": "tools/swarm/generate_http.py",
        "x-descriptor-sha256": hashlib.sha256(wire.DESCRIPTOR.serialized_pb).hexdigest(),
        "security": [{"SwarmCapability": []}],
        "paths": paths,
        "components": {
            "securitySchemes": {
                "SwarmCapability": {
                    "type": "http",
                    "scheme": "bearer",
                    "description": "Short-lived, process/role/scope-bound capability issued by trusted local setup. Never accepted from intent fields.",
                }
            },
            "schemas": {
                message.name: message_schema(message)
                for message in wire.DESCRIPTOR.message_types_by_name.values()
                if message.name not in SERVER_ONLY_MESSAGES
                and not message.name.startswith("Gateway")
            },
        },
    }


def main():
    expected = subprocess.run(
        ["pnpm", "exec", "prettier", "--parser", "yaml"],
        input=json.dumps(document(), indent=2) + "\n",
        text=True,
        capture_output=True,
        cwd=ROOT,
        env={**os.environ, "COREPACK_ENABLE_NETWORK": "0"},
        check=True,
        timeout=30,
    ).stdout
    # Refuse package-manager diagnostics on stdout instead of committing them.
    yaml.safe_load(expected)
    if sys.argv[1:] == ["--write"]:
        OUTPUT.write_text(expected)
    elif sys.argv[1:] == ["--check"]:
        if not OUTPUT.is_file() or OUTPUT.read_text() != expected:
            raise SystemExit("generated swarm HTTP document is stale")
    else:
        raise SystemExit("use --write or --check")


if __name__ == "__main__":
    main()
