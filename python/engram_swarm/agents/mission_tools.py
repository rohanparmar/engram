"""Trusted, bounded mission HTTP tools; model arguments never supply authority.

The operation journal retains immutable request bytes for recovery, not mission
state. Only the authenticated canonical owner grants work or verifies an effect.
"""

from __future__ import annotations

import asyncio
import base64
from contextlib import contextmanager
import fcntl
import hashlib
import math
import os
from pathlib import Path
import re
import secrets
import stat
import time
from urllib.parse import urlencode, urlsplit
from uuid import UUID

import jsonschema
from google.protobuf import json_format

from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.contracts import ContractError, INTENT_VERSION, _scope, _uuid, decode_intent_json
from .codex import DriverError, MAX_TOOL_BYTES, MAX_PLAN_ARGUMENT_BYTES, Tool, _decode, _json

HTTP_BYTES = 7168  # Reserve space for the trusted recovery-key summary/wrapper.
FULL_RESULT_HTTP_BYTES = 65536  # Trusted v6 audit read; model output stays 8192.
RECORD_BYTES = 32768
RECORD_COUNT = 128
NAME = {"type": "string", "pattern": "^[A-Za-z0-9][A-Za-z0-9._:-]{0,127}$", "maxLength": 128}
U64 = {"type": "string", "pattern": "^(0|[1-9][0-9]{0,19})$", "maxLength": 20}
KEY = {
    "type": "string",
    "pattern": "^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$",
}


class MissionToolError(ValueError):
    """Stable diagnostic without credentials, paths or remote debug text."""

    def __init__(self, code, key=None, detail=None):
        self.key, self.detail = key, detail
        super().__init__(code)

    def result(self, key=None):
        return {
            "error": str(self),
            **({"operationKey": key or self.key} if key or self.key else {}),
            **({"errorDetail": _document(self.detail)} if self.detail is not None else {}),
        }


def _object(properties):
    return {
        "type": "object",
        "properties": properties,
        "required": list(properties),
        "additionalProperties": False,
    }


def _skill_schema(operations):
    # Trusted setup selects supported named proposals. The owner still checks
    # its admitted profile and policy before dispatch; tools grant no authority.
    branches = []
    for field in wire.SkillRequest.DESCRIPTOR.oneofs_by_name["operation"].fields:
        if field.name not in operations:
            continue
        branches.append(
            _object(
                {
                    field.json_name: _object(
                        {
                            child.json_name: {"type": "boolean"}
                            if child.type == child.TYPE_BOOL
                            else {
                                "type": "string",
                                "pattern": "^(?:[A-Za-z0-9+/]{22}==)?$",
                                "maxLength": 24,
                            }
                            if child.type == child.TYPE_BYTES
                            else {"anyOf": [NAME, {"type": "string", "const": ""}]}
                            if child.name == "partner_grasp_name"
                            else NAME
                            for child in field.message_type.fields
                        }
                    )
                }
            )
        )
    return {"oneOf": branches}


def _document(message):
    return json_format.MessageToDict(message, always_print_fields_with_no_presence=True)


def _known_enums(message):
    for field, value in message.ListFields():
        for item in value if field.is_repeated else [value]:
            if field.message_type is not None:
                _known_enums(item)
            elif field.enum_type is not None and item not in field.enum_type.values_by_number:
                raise ValueError("unknown enum")


def _fill_omitted_defaults(value, canonical):
    # Only absent protobuf defaults are filled; present values retain exact JSON
    # types and unknown/alias keys remain rejected by canonical comparison.
    if isinstance(canonical, dict):
        if not isinstance(value, dict) or not set(value) <= set(canonical):
            raise ValueError("JSON keys")
        return {
            key: _fill_omitted_defaults(value[key], item) if key in value else item
            for key, item in canonical.items()
        }
    if isinstance(canonical, list):
        if not isinstance(value, list) or len(value) != len(canonical):
            raise ValueError("JSON list")
        return [_fill_omitted_defaults(v, c) for v, c in zip(value, canonical)]
    return value


def _parse(raw, kind):
    try:
        value = _decode(raw)
        message = json_format.ParseDict(
            value, kind(), ignore_unknown_fields=False, max_recursion_depth=16
        )
        _known_enums(message)
        if _json(_fill_omitted_defaults(value, _document(message))) != _json(_document(message)):
            raise ValueError("noncanonical JSON")
        return message
    except (ValueError, TypeError, json_format.ParseError, DriverError):
        raise MissionToolError("INVALID_HTTP_RESPONSE") from None


def _identifier(value):
    _uuid(value)
    return str(UUID(bytes=value))


class MissionTools:
    """One trusted actor/generation/robot binding and its private retry journal."""

    def __init__(
        self,
        *,
        origin,
        bearer_token,
        scope,
        role,
        robot_id,
        actor_id,
        coordinator_generation,
        operation_directory,
        timeout_seconds=2,
        planning_enabled=False,
        assignment_robot_ids=None,
        skill_operations=("navigate", "park"),
        staged=False,
        full=False,
        cooperative_primary_ids=(),
        service_primary_ids=(),
        retained_generation_recovery=False,
    ):
        try:
            parsed = urlsplit(origin)
            if (
                parsed.scheme != "http"
                or parsed.hostname != "127.0.0.1"
                or not parsed.port
                or parsed.netloc != f"127.0.0.1:{parsed.port}"
                or parsed.path
                or parsed.query
                or parsed.fragment
                or not re.fullmatch(r"[0-9a-f]{64}", bearer_token)
                or role not in {"supervisor", "worker"}
                or type(coordinator_generation) is not int
                or not 0 < coordinator_generation < 2**64
                or type(retained_generation_recovery) is not bool
                or type(timeout_seconds) not in (int, float)
                or not math.isfinite(timeout_seconds)
                or not 0 < timeout_seconds <= 5
            ):
                raise ValueError("configuration")
            _scope(scope)
            robot, actor = _identifier(robot_id), _identifier(actor_id)
            if (
                not isinstance(skill_operations, (tuple, list))
                or type(staged) is not bool
                or type(full) is not bool
                or full
                and not staged
                or not 1 <= len(skill_operations) <= (10 if full else 8 if staged else 5)
                or any(
                    operation
                    not in (
                        ("navigate", "park", "lift", "pickup", "place")
                        + (
                            ("cooperative_pickup", "cooperative_place", "loaded_transport")
                            if staged
                            else ()
                        )
                        + (("battery_exchange", "inspect") if full else ())
                    )
                    for operation in skill_operations
                )
                or len(set(skill_operations)) != len(skill_operations)
            ):
                raise ValueError("skill operations")
            if (
                not isinstance(cooperative_primary_ids, (tuple, list))
                or len(cooperative_primary_ids) > 7
                or len(set(cooperative_primary_ids)) != len(cooperative_primary_ids)
                or cooperative_primary_ids
                and (not staged or role != "worker")
            ):
                raise ValueError("cooperative roster")
            if (
                not isinstance(service_primary_ids, (tuple, list))
                or len(service_primary_ids) > 7
                or len(set(service_primary_ids)) != len(service_primary_ids)
                or service_primary_ids
                and (not full or role != "worker")
            ):
                raise ValueError("service roster")
            for primary in (*cooperative_primary_ids, *service_primary_ids):
                _uuid(primary)
                if primary == robot_id:
                    raise ValueError("self consent")
            if assignment_robot_ids is not None:
                if (
                    role != "supervisor"
                    or not isinstance(assignment_robot_ids, (tuple, list))
                    or not 1 <= len(assignment_robot_ids) <= 128
                ):
                    raise ValueError("assignment roster")
                for member in assignment_robot_ids:
                    _uuid(member)
                if len(set(assignment_robot_ids)) != len(assignment_robot_ids):
                    raise ValueError("duplicate assignment robot")
        except (ValueError, TypeError, ContractError):
            raise MissionToolError("INVALID_TRUSTED_CONFIGURATION") from None
        self._planning_enabled = planning_enabled and role == "supervisor"
        self.origin, self._token, self._port = origin, bearer_token, parsed.port
        self._scope = wire.Scope()
        self._scope.CopyFrom(scope)
        self._role, self._robot, self._actor = role, bytes(robot_id), bytes(actor_id)
        self._generation, self._timeout = coordinator_generation, timeout_seconds
        self._retained_generation_recovery = retained_generation_recovery
        self._skill_operations = tuple(sorted(skill_operations))
        self._staged, self._full = staged, full
        self._record_count = 1024 if full else RECORD_COUNT
        self._record_bytes = 65536 if full and self._planning_enabled else RECORD_BYTES
        self._service_primaries = {
            base64.b64encode(member).decode(): bytes(member) for member in service_primary_ids
        }
        self._cooperative_primaries = {
            base64.b64encode(member).decode(): bytes(member) for member in cooperative_primary_ids
        }
        self._assignment_robots = (
            None
            if assignment_robot_ids is None
            else {
                base64.b64encode(member).decode(): bytes(member) for member in assignment_robot_ids
            }
        )
        self._path = f"/v0/swarm/missions/{_identifier(scope.mission_id)}"
        self._directory = Path(operation_directory)
        self._binding = {
            "scope": _document(scope),
            "role": role,
            "robot": robot,
            "actor": actor,
            "generation": str(coordinator_generation),
        }
        if self._assignment_robots is not None:
            self._binding["assignment_robots"] = sorted(self._assignment_robots)
        if self._skill_operations != ("navigate", "park"):
            self._binding["skill_operations"] = list(self._skill_operations)
        if staged:
            self._binding["staged"] = True
            self._binding["cooperative_primaries"] = sorted(self._cooperative_primaries)
        if full:
            self._binding["full"] = True
            self._binding["record_limit"] = self._record_count
            self._binding["record_byte_limit"] = self._record_bytes
            self._binding["service_primaries"] = sorted(self._service_primaries)
        with self._journal() as directory:
            self._records(directory)

    @contextmanager
    def _journal(self):
        fd = None
        try:
            if not self._directory.is_absolute() or self._directory.resolve() != self._directory:
                raise MissionToolError("PRIVATE_JOURNAL_REQUIRED")
            fd = os.open(self._directory, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
            info = os.fstat(fd)
            if info.st_uid != os.geteuid() or stat.S_IMODE(info.st_mode) != 0o700:
                raise MissionToolError("PRIVATE_JOURNAL_REQUIRED")
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            yield fd
        except OSError:
            raise MissionToolError("JOURNAL_UNAVAILABLE") from None
        finally:
            if fd is not None:
                os.close(fd)

    def _read_record(self, directory, name, *, sync=False):
        try:
            if not re.fullmatch(KEY["pattern"], name.removesuffix(".json")) or not name.endswith(
                ".json"
            ):
                raise ValueError("name")
            fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=directory)
            with os.fdopen(fd, "rb") as stream:
                info = os.fstat(stream.fileno())
                if (
                    not stat.S_ISREG(info.st_mode)
                    or info.st_uid != os.geteuid()
                    or stat.S_IMODE(info.st_mode) != 0o600
                    or info.st_nlink != 1
                    or not 0 < info.st_size <= self._record_bytes
                ):
                    raise ValueError("private record")
                raw = stream.read(self._record_bytes + 1)
                record = _decode(raw)
                if (
                    set(record)
                    != {
                        "schema",
                        "binding",
                        "call",
                        "tool",
                        "arguments_sha256",
                        "key",
                        "request",
                        "request_sha256",
                    }
                    or record["schema"] != "engram.swarm-demo/tool-operation.v1"
                    or record["key"] + ".json" != name
                    or not self._valid_record_binding(record["binding"])
                    or record["tool"]
                    not in (
                        {"request_assignment", "propose_plan"}
                        if self._role == "supervisor"
                        else {"request_skill"}
                        | (
                            {"consent_cooperative"}
                            if self._cooperative_primaries or self._service_primaries
                            else set()
                        )
                    )
                    or not isinstance(record["call"], list)
                    or len(record["call"]) != 3
                    or any(not isinstance(v, str) or not 1 <= len(v) <= 256 for v in record["call"])
                ):
                    raise ValueError("record scope")
                body = base64.b64decode(record["request"], validate=True)
                if hashlib.sha256(body).hexdigest() != record["request_sha256"]:
                    raise ValueError("request checksum")
                plan = record["tool"] == "propose_plan"
                intent = (
                    _parse(body, wire.ConstructionPlanIntent) if plan else decode_intent_json(body)
                )
                operation = (
                    "assignment"
                    if self._role == "supervisor"
                    else "cooperative_consent"
                    if record["tool"] == "consent_cooperative"
                    else "skill"
                )
                if (
                    intent.mission_id != self._scope.mission_id
                    or intent.idempotency_key != record["key"]
                    or (
                        not plan
                        and (
                            intent.WhichOneof("operation") != operation
                            or self._intent_robot(intent)
                            not in (
                                self._assignment_robots.values()
                                if self._assignment_robots is not None
                                else (self._robot,)
                            )
                            or (
                                operation == "skill"
                                and intent.skill.request.WhichOneof("operation")
                                not in self._skill_operations
                            )
                            or operation == "skill"
                            and not self._valid_skill_stage(
                                intent.skill.stage_name,
                                intent.skill.request.WhichOneof("operation"),
                            )
                            or operation == "cooperative_consent"
                            and (
                                not self._valid_consent(
                                    intent.cooperative_consent.stage_name,
                                    intent.cooperative_consent.primary_robot_id,
                                )
                            )
                        )
                    )
                    or (
                        plan
                        and intent.schema_version != "engram.swarm-demo/construction-plan-intent.v1"
                    )
                    or _json(_document(intent)) != body
                    or self._fingerprint(record["tool"], self._proposal(intent))
                    != record["arguments_sha256"]
                ):
                    raise ValueError("request mismatch")
                if sync:
                    current = os.stat(name, dir_fd=directory, follow_symlinks=False)
                    if not os.path.samestat(info, current):
                        raise ValueError("record replaced")
                    try:
                        os.fsync(stream.fileno())
                        os.fsync(directory)
                    except OSError:
                        raise MissionToolError("JOURNAL_UNAVAILABLE") from None
                return record
        except MissionToolError:
            raise
        except (OSError, ValueError, TypeError, KeyError, DriverError, ContractError):
            raise MissionToolError("INVALID_OPERATION_JOURNAL") from None

    def _valid_record_binding(self, binding):
        if binding == self._binding:
            return True
        if not self._retained_generation_recovery or not isinstance(binding, dict):
            return False
        generation = binding.get("generation")
        return (
            isinstance(generation, str)
            and re.fullmatch(r"[1-9][0-9]{0,19}", generation) is not None
            and int(generation) < self._generation
            and binding == {**self._binding, "generation": generation}
        )

    def _require_current_operation(self, record):
        if record["binding"]["generation"] != str(self._generation):
            raise MissionToolError("STALE_OPERATION_GENERATION", record["key"])

    def _accept_requested(self, directory, record, *, create=False):
        # Append-only marker distinguishes stateless preview from an ambiguous
        # acceptance request. The original intent/key remains immutable.
        name = record["key"] + ".accept"
        expected = bytes.fromhex(record["request_sha256"])
        if create:
            try:
                fd = os.open(
                    name,
                    os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW,
                    0o600,
                    dir_fd=directory,
                )
            except FileExistsError:
                pass
            else:
                with os.fdopen(fd, "wb") as stream:
                    stream.write(expected)
                    stream.flush()
                    os.fsync(stream.fileno())
                os.fsync(directory)
        try:
            fd = os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=directory)
        except FileNotFoundError:
            return False
        with os.fdopen(fd, "rb") as stream:
            info = os.fstat(stream.fileno())
            if (
                record["tool"] != "propose_plan"
                or not stat.S_ISREG(info.st_mode)
                or info.st_uid != os.geteuid()
                or stat.S_IMODE(info.st_mode) != 0o600
                or info.st_nlink != 1
                or info.st_size != 32
                or stream.read(33) != expected
            ):
                raise MissionToolError("INVALID_OPERATION_JOURNAL")
            os.fsync(stream.fileno())
            os.fsync(directory)
        return True

    def _records(self, directory):
        records = []
        with os.scandir(directory) as entries:
            for index, entry in enumerate(entries):
                if index >= self._record_count * 2:
                    raise MissionToolError("JOURNAL_LIMIT")
                if entry.name.endswith(".accept"):
                    record = self._read_record(
                        directory, entry.name.removesuffix(".accept") + ".json"
                    )
                    self._accept_requested(directory, record)
                else:
                    if len(records) >= self._record_count:
                        raise MissionToolError("JOURNAL_LIMIT")
                    records.append(self._read_record(directory, entry.name))
        return sorted(records, key=lambda record: record["key"])

    @staticmethod
    def _fingerprint(name, arguments):
        return hashlib.sha256(_json([name, arguments])).hexdigest()

    def _proposal(self, intent):
        if isinstance(intent, wire.ConstructionPlanIntent):
            return {
                "expectedRevision": str(intent.expected_revision),
                "nodes": [_document(node) for node in intent.nodes],
            }
        operation = intent.WhichOneof("operation")
        value = getattr(intent, operation)
        revisions = {item.aggregate: str(item.revision) for item in intent.expected_revisions}
        result = {
            "taskName": value.task_name,
            "taskRevision": revisions["task." + value.task_name],
            "robotRevision": revisions["robot." + _identifier(self._intent_robot(intent))],
        }
        if operation == "skill":
            result["request"] = _document(value.request)
            if self._staged:
                result["stageName"] = value.stage_name
        elif operation == "cooperative_consent":
            result["stageName"] = value.stage_name
            result["primaryRobotId"] = base64.b64encode(value.primary_robot_id).decode()
        elif self._assignment_robots is not None:
            result["robotId"] = base64.b64encode(value.robot_id).decode()
        return result

    @staticmethod
    def _intent_robot(intent):
        operation = intent.WhichOneof("operation")
        value = getattr(intent, operation)
        return value.partner_robot_id if operation == "cooperative_consent" else value.robot_id

    def _retain(self, name, call):
        identity = [call.thread_id, call.turn_id, call.call_id]
        if any(not isinstance(v, str) or not 1 <= len(v) <= 256 for v in identity):
            raise MissionToolError("INVALID_CALL_ID")
        fingerprint = self._fingerprint(name, call.arguments)
        with self._journal() as directory:
            records = self._records(directory)
            for record in records:
                if record["call"] == identity:
                    if record["arguments_sha256"] != fingerprint:
                        raise MissionToolError("IDEMPOTENCY_CONFLICT", record["key"])
                    return record, False
            for record in records:
                if record["arguments_sha256"] == fingerprint:
                    return record, False  # A fresh model call cannot replace an ambiguous key.
            if len(records) >= self._record_count:
                raise MissionToolError("JOURNAL_LIMIT")
            value = (time.time_ns() // 1_000_000) << 80
            value |= 7 << 76 | secrets.randbits(12) << 64 | 2 << 62 | secrets.randbits(62)
            key = str(UUID(int=value))
            args = call.arguments
            if name == "propose_plan":
                intent = wire.ConstructionPlanIntent(
                    schema_version="engram.swarm-demo/construction-plan-intent.v1",
                    mission_id=self._scope.mission_id,
                    idempotency_key=key,
                    expected_revision=int(args["expectedRevision"]),
                )
                for node in args["nodes"]:
                    json_format.ParseDict(node, intent.nodes.add())
                body = _json(_document(intent))
            else:
                robot = (
                    self._assignment_robots[args["robotId"]]
                    if name == "request_assignment" and self._assignment_robots is not None
                    else self._robot
                )
                intent = wire.WorkerIntent(
                    schema_version="engram.swarm-demo/intent.v2"
                    if self._staged
                    and name != "request_assignment"
                    and (name == "consent_cooperative" or args.get("stageName"))
                    else INTENT_VERSION,
                    mission_id=self._scope.mission_id,
                    idempotency_key=key,
                )
                for aggregate, revision in sorted(
                    {
                        "task." + args["taskName"]: args["taskRevision"],
                        "robot." + _identifier(robot): args["robotRevision"],
                    }.items()
                ):
                    intent.expected_revisions.add(aggregate=aggregate, revision=int(revision))
                if name == "consent_cooperative":
                    operation = intent.cooperative_consent
                    operation.task_name, operation.stage_name = args["taskName"], args["stageName"]
                    operation.primary_robot_id = {
                        **self._cooperative_primaries,
                        **self._service_primaries,
                    }[args["primaryRobotId"]]
                    operation.partner_robot_id = self._robot
                else:
                    operation = intent.assignment if name == "request_assignment" else intent.skill
                    operation.task_name, operation.robot_id = args["taskName"], robot
                    if name == "request_skill":
                        json_format.ParseDict(args["request"], operation.request)
                        if self._staged:
                            operation.stage_name = args["stageName"]
                body = _json(_document(intent))
                decode_intent_json(body)
            record = {
                "schema": "engram.swarm-demo/tool-operation.v1",
                "binding": self._binding,
                "call": identity,
                "tool": name,
                "arguments_sha256": fingerprint,
                "key": key,
                "request": base64.b64encode(body).decode(),
                "request_sha256": hashlib.sha256(body).hexdigest(),
            }
            raw = _json(record)
            if len(raw) > self._record_bytes:
                raise MissionToolError("JOURNAL_LIMIT")
            try:
                fd = os.open(
                    key + ".json",
                    os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW,
                    0o600,
                    dir_fd=directory,
                )
                with os.fdopen(fd, "wb") as stream:
                    stream.write(raw)
                    stream.flush()
                    os.fsync(stream.fileno())
                os.fsync(directory)
            except OSError:
                raise MissionToolError("JOURNAL_UNAVAILABLE", key) from None
            return record, True

    async def _post(self, record):
        key = record["key"]
        try:
            # Recheck and sync even after a prior partial fsync failure or restart.
            with self._journal() as directory:
                retained = self._read_record(directory, key + ".json", sync=True)
                if retained != record:
                    raise MissionToolError("INVALID_OPERATION_JOURNAL")
            self._require_current_operation(record)
            route = (
                "assignments:request"
                if record["tool"] == "request_assignment"
                else "skills:request"
            )
            if record["tool"] == "consent_cooperative":
                route = "cooperative:consent"
            if record["tool"] == "propose_plan":
                intent = _parse(
                    base64.b64decode(record["request"], validate=True), wire.ConstructionPlanIntent
                )
                route = (
                    "plans/"
                    + hashlib.sha256(intent.SerializeToString(deterministic=True)).hexdigest()
                    + ":accept"
                )
            receipt = await self._http(
                "POST",
                self._path + "/" + route,
                base64.b64decode(record["request"], validate=True),
                wire.IntentReceipt,
                key,
            )
            if (
                receipt.mission_id != self._scope.mission_id
                or receipt.idempotency_key != key
                or len(receipt.intent_sha256) != 32
            ):
                raise MissionToolError("INVALID_HTTP_RESPONSE")
            return {"receipt": _document(receipt), "operationKey": key}
        except (MissionToolError, OSError) as error:
            if isinstance(error, MissionToolError):
                return error.result(key)
            return {"error": "JOURNAL_UNAVAILABLE", "operationKey": key}

    async def _result(self, query, record=None):
        if self._full:
            query.max_items = 1
            query.max_response_bytes = FULL_RESULT_HTTP_BYTES
        result = await self._get(
            "results",
            query,
            wire.MissionResult,
            response_limit=FULL_RESULT_HTTP_BYTES if self._full else HTTP_BYTES,
        )
        if result.schema_version != "engram.swarm-demo/result.v1":
            raise MissionToolError("INVALID_HTTP_RESPONSE")
        by_key = query.WhichOneof("selector") == "idempotency_key"
        if not result.found:
            if (
                not by_key
                or result.HasField("original_receipt")
                or result.HasField("original_intent")
                or result.HasField("summary")
                or result.history
                or result.has_more
            ):
                raise MissionToolError("INVALID_HTTP_RESPONSE")
        elif by_key:
            receipt = result.original_receipt
            if (
                not result.HasField("original_receipt")
                or receipt.idempotency_key != query.idempotency_key
                or receipt.mission_id != self._scope.mission_id
                or len(receipt.intent_sha256) != 32
            ):
                raise MissionToolError("INVALID_HTTP_RESPONSE")
            if self._role == "worker":
                if not result.HasField("original_intent"):
                    raise MissionToolError("INVALID_HTTP_RESPONSE")
                original = _json(_document(result.original_intent))
                intent = decode_intent_json(original)
                if (
                    intent.idempotency_key != query.idempotency_key
                    or intent.mission_id != self._scope.mission_id
                    or self._intent_robot(intent) != self._robot
                ):
                    raise MissionToolError("HTTP_SCOPE_MISMATCH")
                if record is not None and original != base64.b64decode(
                    record["request"], validate=True
                ):
                    raise MissionToolError("ORIGINAL_REQUEST_MISMATCH")
            elif result.HasField("original_intent"):
                raise MissionToolError("INVALID_HTTP_RESPONSE")
            elif record is not None and record["binding"]["generation"] != str(self._generation):
                # Supervisor replies omit original_intent. Assignment receipts
                # bind its canonical protobuf using the mission owner's hash.
                original = decode_intent_json(base64.b64decode(record["request"], validate=True))
                data = original.SerializeToString(deterministic=True)
                expected = hashlib.sha256(
                    b"ENGRAM\0SWARM_MISSION_REQUEST\0V1\0assign"
                    + len(data).to_bytes(8, "big")
                    + data
                ).digest()
                if receipt.intent_sha256 != expected:
                    raise MissionToolError("ORIGINAL_REQUEST_MISMATCH")
        elif (
            result.HasField("original_receipt")
            or result.HasField("original_intent")
            or result.summary.decision.execution_id != query.execution_id
        ):
            raise MissionToolError("INVALID_HTTP_RESPONSE")
        return result

    def _model_result(self, result, key=None):
        """Bound presentation only after full scope/original-request validation."""
        document = _document(result)
        response = {"result": document, **({"operationKey": key} if key else {})}
        if not self._full or len(_json(response)) <= MAX_TOOL_BYTES:
            return response
        omitted = []
        outcomes = []
        if result.HasField("summary") and result.summary.HasField("latest_outcome"):
            outcomes.append(
                (
                    "/result/summary/latestOutcome/observationIds",
                    result.summary.latest_outcome,
                    document["summary"]["latestOutcome"],
                )
            )
        for index, entry in enumerate(result.history):
            if entry.WhichOneof("operation") == "outcome":
                outcomes.append(
                    (
                        f"/result/history/{index}/outcome/observationIds",
                        entry.outcome,
                        document["history"][index]["outcome"],
                    )
                )
        for location, outcome, public in outcomes:
            if not outcome.observation_ids:
                continue
            if len(outcome.observation_ids) > 512:
                raise MissionToolError("INVALID_HTTP_RESPONSE")
            digest = hashlib.sha256(b"engram.swarm-demo/ordered-observation-ids.v1\0")
            for ident in outcome.observation_ids:
                _uuid(ident)
                digest.update(ident)
            omitted.append(
                {
                    "jsonPointer": location,
                    "count": len(outcome.observation_ids),
                    "orderedIdsSha256": digest.hexdigest(),
                    "verificationId": public["verificationId"],
                    "outcomeId": public["outcomeId"],
                }
            )
            del public["observationIds"]
        if omitted:
            response["evidenceProjection"] = {
                "schemaVersion": "engram.swarm-demo/model-evidence-projection.v1",
                "omittedObservationLists": omitted,
                "fullResultProtobufSha256": hashlib.sha256(
                    result.SerializeToString(deterministic=True)
                ).hexdigest(),
                "auditRead": {
                    "method": "GET",
                    "path": self._path + "/results",
                    "executionId": document["summary"]["decision"]["executionId"],
                    "afterMissionSequence": str(max(0, result.history[0].mission_sequence - 1))
                    if result.history
                    else str(result.next_after_mission_sequence),
                    "maxItems": 1,
                    "maxResponseBytes": FULL_RESULT_HTTP_BYTES,
                    "instructions": "Authenticated audit HTTP read returns complete original observation IDs. This model view omits only the listed arrays; canonical history is unchanged. Match the referenced original outcome and verification IDs when the latest summary advances.",
                },
            }
        return response

    async def _retry(self, key):
        try:
            with self._journal() as directory:
                record = self._read_record(directory, key + ".json")
                if record["tool"] == "propose_plan":
                    # The plan receipt also hashes trusted nominal inputs that
                    # this journal does not retain; it cannot prove an old plan.
                    self._require_current_operation(record)
                if record["tool"] == "propose_plan" and not self._accept_requested(
                    directory, record
                ):
                    raise MissionToolError("PLAN_NOT_ACCEPT_REQUESTED", key)
            query = wire.MissionResultRequest(
                mission_id=self._scope.mission_id,
                idempotency_key=key,
                max_items=8,
                max_response_bytes=HTTP_BYTES,
            )
            result = await self._result(query, record)
            if result.found:
                return self._model_result(result, key)
            return await self._post(record)
        except (MissionToolError, ContractError) as error:
            if isinstance(error, MissionToolError):
                return error.result(key)
            return {"error": "INVALID_HTTP_RESPONSE", "operationKey": key}

    def tools(self):
        context_name = "get_mission_context" if self._role == "supervisor" else "get_worker_context"
        mutation = "request_assignment" if self._role == "supervisor" else "request_skill"
        proposal = {"taskName": NAME, "taskRevision": U64, "robotRevision": U64}
        if mutation == "request_skill":
            proposal["request"] = _skill_schema(self._skill_operations)
            if self._staged:
                proposal["stageName"] = (
                    {"anyOf": [NAME, {"type": "string", "const": ""}]} if self._full else NAME
                )
        elif self._assignment_robots is not None:
            proposal["robotId"] = {"type": "string", "enum": sorted(self._assignment_robots)}
        specs = {
            context_name: (
                "Read current scoped mission state and original local recovery keys.",
                _object(
                    {
                        "afterTaskName": {"type": "string", "maxLength": 128},
                        "expectedMissionSequence": U64,
                        "maxTasks": {"type": "integer", "minimum": 1, "maximum": 32},
                    }
                ),
            ),
            "get_execution": (
                "Read an original result only. Pending/UNKNOWN is not verified success.",
                _object(
                    {
                        "selector": {
                            "oneOf": [
                                _object({"idempotencyKey": KEY}),
                                _object({"executionId": {"type": "string", "maxLength": 24}}),
                            ]
                        },
                        "afterMissionSequence": U64,
                        "maxItems": {"type": "integer", "minimum": 1, "maximum": 16},
                    }
                ),
            ),
            mutation: (
                "Propose work using observed task/robot revisions. A receipt records admission or denial, not verified effect.",
                _object(proposal),
            ),
            "retry_operation": (
                "Recover original key first; only if absent and from the current generation resend the exact saved request. Never create a replacement key.",
                _object({"idempotencyKey": KEY}),
            ),
        }
        if self._cooperative_primaries or self._service_primaries:
            specs["consent_cooperative"] = (
                "Propose your participation in one observed cooperative stage. Consent grants no dispatch authority; read fresh revisions after admission.",
                _object(
                    {
                        "taskName": NAME,
                        "stageName": {"anyOf": [NAME, {"type": "string", "const": ""}]}
                        if self._service_primaries
                        else NAME,
                        "taskRevision": U64,
                        "robotRevision": U64,
                        "primaryRobotId": {
                            "type": "string",
                            "enum": sorted(
                                set(self._cooperative_primaries) | set(self._service_primaries)
                            ),
                        },
                    }
                ),
            )
        if self._planning_enabled:
            specs.update(
                {
                    "get_plan_context": (
                        "Read the current accepted plan revision and frozen requirement count; paginate using the returned revision.",
                        _object(
                            {
                                "expectedRevision": U64,
                                "afterTaskName": {"type": "string", "maxLength": 128},
                                "maxNodes": {"type": "integer", "minimum": 1, "maximum": 8},
                            }
                        ),
                    ),
                    "propose_plan": (
                        "Preview a complete same-goal DAG against trusted qualifications. Does not accept, assign or execute work.",
                        _object(
                            {
                                "expectedRevision": U64,
                                "nodes": {
                                    "type": "array",
                                    "minItems": 1,
                                    "maxItems": 128,
                                    "items": _object(
                                        {
                                            "taskName": NAME,
                                            "dependsOn": {
                                                "type": "array",
                                                "items": NAME,
                                                "maxItems": 127,
                                            },
                                            "preferredWorkerNames": {
                                                "type": "array",
                                                "items": NAME,
                                                "minItems": 1,
                                                "maxItems": 128,
                                            },
                                        }
                                    ),
                                },
                            }
                        ),
                    ),
                    "accept_plan": (
                        "Submit the exact saved proposal for current owner revalidation. Receipt grants no execution authority. Recover ambiguous responses through retry_operation.",
                        _object({"idempotencyKey": KEY}),
                    ),
                }
            )
        return tuple(
            Tool(
                name,
                description,
                schema,
                lambda call, name=name, schema=schema: self._handle(name, schema, call),
                max_argument_bytes=self._argument_limit(name),
            )
            for name, (description, schema) in specs.items()
        )

    def _argument_limit(self, name):
        return (
            MAX_PLAN_ARGUMENT_BYTES
            if self._full and self._planning_enabled and name == "propose_plan"
            else MAX_TOOL_BYTES
        )

    def _valid_skill_stage(self, stage, operation):
        if not self._staged:
            return not stage
        return (
            operation != "battery_exchange"
            if stage
            else self._full and operation in {"navigate", "battery_exchange"}
        )

    def _valid_consent(self, stage, primary):
        return (
            primary in self._cooperative_primaries.values()
            if stage
            else self._full and primary in self._service_primaries.values()
        )

    def _task_in_scope(self, task):
        if task.assigned_robot_id == self._robot:
            return all(skill.robot_id == self._robot for skill in task.skills)
        if self._full and task.assigned_robot_id in self._service_primaries.values():
            return (
                bool(task.skills)
                and not task.stages
                and all(
                    skill.robot_id == task.assigned_robot_id
                    and not skill.stage_name
                    and skill.request.WhichOneof("operation") == "battery_exchange"
                    and skill.partner_robot_id == self._robot
                    for skill in task.skills
                )
            )
        if not self._staged or task.assigned_robot_id not in self._cooperative_primaries.values():
            return False
        stages = {
            stage.definition.stage_name
            for stage in task.stages
            if stage.primary_robot_id == task.assigned_robot_id
            and stage.partner_robot_id == self._robot
        }
        return bool(stages) and all(
            skill.robot_id == task.assigned_robot_id and skill.stage_name in stages
            for skill in task.skills
        )

    async def _handle(self, name, schema, call):
        try:
            if len(_json(call.arguments)) > self._argument_limit(
                name
            ) or not jsonschema.Draft202012Validator(schema).is_valid(call.arguments):
                raise MissionToolError("INVALID_ARGUMENT")
            if name == "request_skill" and not self._valid_skill_stage(
                call.arguments.get("stageName", ""),
                json_format.ParseDict(call.arguments["request"], wire.SkillRequest()).WhichOneof(
                    "operation"
                ),
            ):
                raise MissionToolError("INVALID_ARGUMENT")
            if name == "consent_cooperative" and not self._valid_consent(
                call.arguments["stageName"],
                base64.b64decode(call.arguments["primaryRobotId"], validate=True),
            ):
                raise MissionToolError("INVALID_ARGUMENT")
            if name in {"get_mission_context", "get_worker_context"}:
                query = wire.MissionContextRequest(
                    mission_id=self._scope.mission_id,
                    after_task_name=call.arguments["afterTaskName"],
                    expected_mission_sequence=int(call.arguments["expectedMissionSequence"]),
                    max_tasks=call.arguments["maxTasks"],
                    max_response_bytes=HTTP_BYTES,
                )
                context = await self._get("context", query, wire.MissionContext)
                if (
                    context.schema_version != "engram.swarm-demo/context.v1"
                    or context.coordinator_generation != self._generation
                    or context.evidence_class != "SIMULATED"
                ):
                    raise MissionToolError("INVALID_HTTP_RESPONSE")
                if self._role == "worker" and any(
                    not self._task_in_scope(task) for task in context.tasks
                ):
                    raise MissionToolError("HTTP_SCOPE_MISMATCH")
                with self._journal() as directory:
                    records = self._records(directory)
                result = {
                    "context": _document(context),
                    "unreconciledOperationKeys": [r["key"] for r in records[-16:]],
                    "moreOperationKeys": len(records) > 16,
                }
            elif name == "get_execution":
                query = json_format.ParseDict(
                    call.arguments["selector"], wire.MissionResultRequest()
                )
                query.mission_id = self._scope.mission_id
                query.after_mission_sequence = int(call.arguments["afterMissionSequence"])
                query.max_items, query.max_response_bytes = call.arguments["maxItems"], HTTP_BYTES
                if query.WhichOneof("selector") == "execution_id":
                    _uuid(query.execution_id)
                    if (
                        base64.b64encode(query.execution_id).decode()
                        != call.arguments["selector"]["executionId"]
                    ):
                        raise MissionToolError("INVALID_ARGUMENT")
                result = self._model_result(await self._result(query))
            elif name == "get_plan_context":
                query = json_format.ParseDict(call.arguments, wire.ConstructionPlanContextRequest())
                query.mission_id = self._scope.mission_id
                context = await self._get("plans/context", query, wire.ConstructionPlanContext)
                if context.schema_version != "engram.swarm-demo/construction-plan-context.v1":
                    raise MissionToolError("INVALID_HTTP_RESPONSE")
                result = {"context": _document(context)}
            elif name == "propose_plan":
                record, _ = self._retain(name, call)
                self._require_current_operation(record)
                body = base64.b64decode(record["request"], validate=True)
                intent = _parse(body, wire.ConstructionPlanIntent)
                candidate = await self._http(
                    "POST",
                    self._path + "/plans:propose",
                    body,
                    wire.ConstructionPlanCandidate,
                    record["key"],
                    expected_status=200,
                    response_limit=65536,
                )
                if (
                    candidate.scope != self._scope
                    or not candidate.HasField("proposed_plan")
                    or candidate.proposed_plan.revision != intent.expected_revision + 1
                    or candidate.intent_sha256
                    != hashlib.sha256(intent.SerializeToString(deterministic=True)).digest()
                ):
                    raise MissionToolError("INVALID_HTTP_RESPONSE", record["key"])
                result = {
                    "operationKey": record["key"],
                    "intentSha256": candidate.intent_sha256.hex(),
                    "proposedRevision": str(candidate.proposed_plan.revision),
                    "committed": False,
                }
            elif name == "accept_plan":
                with self._journal() as directory:
                    record = self._read_record(
                        directory, call.arguments["idempotencyKey"] + ".json"
                    )
                    if record["tool"] != "propose_plan":
                        raise MissionToolError("INVALID_ARGUMENT")
                    self._require_current_operation(record)
                    self._accept_requested(directory, record, create=True)
                result = await self._retry(record["key"])
            elif name in {"request_assignment", "request_skill", "consent_cooperative"}:
                record, created = self._retain(name, call)
                result = (
                    await self._post(record)
                    if created
                    else {"error": "OPERATION_UNRESOLVED", "operationKey": record["key"]}
                )
            else:
                result = await self._retry(call.arguments["idempotencyKey"])
            if len(_json(result)) > MAX_TOOL_BYTES:
                raise MissionToolError("TOOL_OUTPUT_LIMIT", result.get("operationKey"))
            return result
        except (MissionToolError, DriverError) as error:
            return error.result() if isinstance(error, MissionToolError) else {"error": str(error)}
        except (ValueError, TypeError, OverflowError, ContractError, json_format.ParseError):
            return {"error": "INVALID_ARGUMENT"}

    async def _get(self, route, message, kind, *, response_limit=HTTP_BYTES):
        query = _document(message)
        query.pop("missionId")
        result = await self._http(
            "GET",
            self._path + "/" + route + "?" + urlencode(query),
            b"",
            kind,
            response_limit=response_limit,
        )
        if result.scope != self._scope:
            raise MissionToolError("HTTP_SCOPE_MISMATCH")
        return result

    async def _http(
        self, method, path, body, kind, key=None, *, expected_status=None, response_limit=HTTP_BYTES
    ):
        writer = None
        try:
            async with asyncio.timeout(self._timeout):
                reader, writer = await asyncio.open_connection("127.0.0.1", self._port, limit=8192)
                headers = {
                    "Host": self.origin.removeprefix("http://"),
                    "Authorization": "Bearer " + self._token,
                    "Origin": self.origin,
                    "Connection": "close",
                    "Accept": "application/json",
                }
                if method == "POST":
                    headers.update(
                        {
                            "Content-Type": "application/json",
                            "Content-Length": str(len(body)),
                            "Idempotency-Key": key,
                        }
                    )
                head = (
                    f"{method} {path} HTTP/1.1\r\n"
                    + "".join(f"{name}: {value}\r\n" for name, value in headers.items())
                    + "\r\n"
                )
                writer.write(head.encode("ascii") + body)
                await writer.drain()
                response = await reader.readuntil(b"\r\n\r\n")
                lines = response.decode("ascii").split("\r\n")
                match = re.fullmatch(r"HTTP/1\.[01] ([0-9]{3}) [^\r\n]*", lines[0])
                fields = {}
                for line in lines[1:-2]:
                    name, value = line.split(":", 1)
                    name = name.lower()
                    if name in fields:
                        raise ValueError("duplicate header")
                    fields[name] = value.strip()
                if (
                    not match
                    or fields.get("content-type") != "application/json"
                    or "transfer-encoding" in fields
                    or "content-encoding" in fields
                ):
                    raise ValueError("framing")
                length = fields.get("content-length", "")
                if not re.fullmatch(r"[1-9][0-9]{0,4}", length) or int(length) > response_limit:
                    raise MissionToolError("HTTP_RESPONSE_LIMIT")
                raw = await reader.readexactly(int(length))
                status = int(match.group(1))
                if status != (expected_status or (200 if method == "GET" else 202)):
                    error = _parse(raw, wire.Error)
                    if error.code not in wire.ErrorCode.values() or error.code == 0:
                        raise ValueError("error code")
                    _uuid(error.correlation_id)
                    error.ClearField("reason")
                    raise MissionToolError(wire.ErrorCode.Name(error.code), detail=error)
                return _parse(raw, kind)
        except (
            TimeoutError,
            OSError,
            asyncio.IncompleteReadError,
            asyncio.LimitOverrunError,
            UnicodeError,
            ValueError,
            ContractError,
        ) as error:
            if isinstance(error, MissionToolError):
                raise
            raise MissionToolError("HTTP_UNAVAILABLE") from None
        finally:
            if writer is not None:
                writer.close()
                try:
                    async with asyncio.timeout(0.2):
                        await writer.wait_closed()
                except (OSError, TimeoutError):
                    pass
