"""Real loopback TCP and generated protobufs; synthetic HTTP, never LIVE/owner proof."""

from __future__ import annotations

import asyncio
import base64
from contextlib import contextmanager
import http.server
import hashlib
import json
import os
from pathlib import Path
import socket
import stat
import sys
import tempfile
import threading
import unittest
from unittest.mock import patch
from urllib.parse import parse_qs, urlsplit
from uuid import UUID

from google.protobuf import json_format
from engram.demo.v1 import swarm_pb2 as wire
from engram.v1 import authorization_pb2
from engram_swarm.agents.codex import CodexDriver, ToolCall, _closed_schema
from engram_swarm.agents import mission_tools
from engram_swarm.agents.mission_tools import MissionToolError, MissionTools


def uid(n):
    return UUID(f"00000000-0000-7000-8000-{n:012x}").bytes


SCOPE = wire.Scope(
    tenant_id=uid(1), site_id=uid(2), mission_id=uid(3), run_id=uid(4), purpose="tools-test"
)
TOKEN = "ab" * 32


def encoded(message):
    return json.dumps(
        json_format.MessageToDict(message, always_print_fields_with_no_presence=True),
        separators=(",", ":"),
    ).encode()


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_args):
        pass

    def do_GET(self):
        self.respond()

    def do_POST(self):
        self.respond()

    def respond(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        request = {
            "method": self.command,
            "path": self.path,
            "headers": dict(self.headers),
            "body": body,
        }
        self.server.requests.append(request)
        status, payload = self.server.reply(request)
        request["response_status"], request["response_body"] = status, payload
        if status == 0:
            self.connection.shutdown(socket.SHUT_RDWR)
            self.connection.close()
            return
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.send_header("Connection", "close")
        self.end_headers()
        try:
            self.wfile.write(payload)
        except (BrokenPipeError, ConnectionResetError):
            pass


@contextmanager
def endpoint(reply):
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    server.daemon_threads = True
    server.requests, server.reply = [], reply
    thread = threading.Thread(target=lambda: server.serve_forever(poll_interval=0.01), daemon=True)
    thread.start()
    try:
        yield server, f"http://127.0.0.1:{server.server_port}"
    finally:
        server.shutdown()
        server.server_close()
        thread.join(2)
        if evidence := os.environ.get("ENGRAM_MISSION_TOOL_EVIDENCE_DIR"):
            transcript = [
                {
                    **{key: request[key] for key in ("method", "path")},
                    "headers": {
                        key: value
                        for key, value in request["headers"].items()
                        if key.lower() != "authorization"
                    },
                    "request_base64": base64.b64encode(request["body"]).decode(),
                    "response_status": request.get("response_status"),
                    "response_base64": base64.b64encode(request.get("response_body", b"")).decode(),
                }
                for request in server.requests
            ]
            (Path(evidence) / f"tcp-{server.server_port}.json").write_text(
                json.dumps({"evidence_class": "SYNTHETIC_HTTP", "requests": transcript}) + "\n"
            )


def context():
    return wire.MissionContext(
        schema_version="engram.swarm-demo/context.v1",
        scope=SCOPE,
        goal_sha256=b"g" * 32,
        design_sha256=b"d" * 32,
        scene_sha256=b"s" * 32,
        profile_sha256=b"p" * 32,
        mission_sequence=5,
        coordinator_generation=2,
        evidence_class="SIMULATED",
    )


class MissionToolsTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        child_directory = os.environ.get("ENGRAM_SWARM_FIFO_CHILD_DIRECTORY")
        self.temporary = (
            None if child_directory else tempfile.TemporaryDirectory(prefix="swarm-tool-journal-")
        )
        self.directory = Path(child_directory or self.temporary.name).resolve()

    def tearDown(self):
        if self.temporary is not None:
            self.temporary.cleanup()

    def adapter(self, origin, role="worker", **changes):
        values = dict(
            origin=origin,
            bearer_token=TOKEN,
            scope=SCOPE,
            role=role,
            robot_id=uid(5),
            actor_id=uid(6),
            coordinator_generation=2,
            operation_directory=self.directory,
            timeout_seconds=1,
        )
        values.update(changes)
        return MissionTools(**values)

    async def call(self, adapter, name, arguments, call_id="call-one"):
        tool = next(t for t in adapter.tools() if t.name == name)
        _closed_schema(tool.input_schema)
        return await tool.handler(ToolCall("thread-one", "turn-one", call_id, arguments))

    async def test_full_large_result_projects_explicit_evidence_refs_after_actual_http(self):
        outcome = wire.MissionOutcomeContext(
            outcome_id=uid(40),
            verification_id=uid(41),
            status=authorization_pb2.ACTION_OUTCOME_STATUS_OUTCOME_UNKNOWN,
            verdict=wire.EFFECT_VERDICT_UNKNOWN,
            observation_ids=[uid(1000 + i) for i in range(512)],
            task_revision=7,
        )
        result = wire.MissionResult(
            schema_version="engram.swarm-demo/result.v1",
            scope=SCOPE,
            found=True,
            mission_sequence=20,
            summary=wire.MissionExecutionSummary(
                decision=wire.MissionDecisionContext(execution_id=uid(9)),
                latest_outcome=outcome,
            ),
            history=[
                wire.MissionExecutionEntry(
                    mission_sequence=19,
                    event_id=uid(42),
                    outcome=outcome,
                )
            ],
            next_after_mission_sequence=19,
            has_more=True,
        )
        original = result.SerializeToString(deterministic=True)
        self.assertGreater(len(encoded(result)), 8192)
        arguments = {
            "selector": {"executionId": base64.b64encode(uid(9)).decode()},
            "afterMissionSequence": "0",
            "maxItems": 16,
        }
        with endpoint(lambda _request: (200, encoded(result))) as (server, origin):
            adapter = self.adapter(origin, full=True, staged=True)
            reply = await self.call(adapter, "get_execution", arguments)
            self.assertNotIn("error", reply, reply)
            query = parse_qs(urlsplit(server.requests[0]["path"]).query)
            self.assertEqual(query["maxResponseBytes"], ["65536"])
            self.assertEqual(query["maxItems"], ["1"])
        self.assertLessEqual(len(mission_tools._json(reply)), 8192)
        self.assertEqual(result.SerializeToString(deterministic=True), original)
        projected = reply["result"]
        self.assertEqual(
            projected["summary"]["decision"]["executionId"], base64.b64encode(uid(9)).decode()
        )
        self.assertEqual(projected["summary"]["latestOutcome"]["verdict"], "EFFECT_VERDICT_UNKNOWN")
        self.assertEqual(projected["history"][0]["eventId"], base64.b64encode(uid(42)).decode())
        self.assertTrue(projected["hasMore"])
        self.assertEqual(projected["nextAfterMissionSequence"], "19")
        projection = reply["evidenceProjection"]
        self.assertEqual(
            projection["fullResultProtobufSha256"],
            mission_tools.hashlib.sha256(original).hexdigest(),
        )
        self.assertEqual(len(projection["omittedObservationLists"]), 2)
        digest = mission_tools.hashlib.sha256(b"engram.swarm-demo/ordered-observation-ids.v1\0")
        for ident in outcome.observation_ids:
            digest.update(ident)
        for item in projection["omittedObservationLists"]:
            self.assertEqual(item["count"], 512)
            self.assertEqual(item["orderedIdsSha256"], digest.hexdigest())
            self.assertEqual(item["verificationId"], base64.b64encode(uid(41)).decode())
        self.assertNotIn("observationIds", projected["summary"]["latestOutcome"])
        self.assertNotIn("observationIds", projected["history"][0]["outcome"])

    async def test_full_compact_retry_still_checks_exact_original_intent_before_projection(self):
        original = wire.WorkerIntent()
        changed = False

        def reply(request):
            if request["method"] == "POST":
                json_format.Parse(request["body"], original)
                return 202, encoded(
                    wire.IntentReceipt(
                        idempotency_key=original.idempotency_key,
                        mission_id=SCOPE.mission_id,
                        intent_sha256=b"i" * 32,
                        execution_id=uid(20),
                    )
                )
            result = wire.MissionResult(
                schema_version="engram.swarm-demo/result.v1",
                scope=SCOPE,
                found=True,
                original_intent=original,
                original_receipt=wire.IntentReceipt(
                    idempotency_key=original.idempotency_key,
                    mission_id=SCOPE.mission_id,
                    intent_sha256=b"i" * 32,
                    execution_id=uid(20),
                ),
                summary=wire.MissionExecutionSummary(
                    decision=wire.MissionDecisionContext(execution_id=uid(20)),
                    latest_outcome=wire.MissionOutcomeContext(
                        outcome_id=uid(40),
                        verification_id=uid(41),
                        observation_ids=[uid(1000 + i) for i in range(512)],
                    ),
                ),
            )
            if changed:
                result.original_intent.skill.request.navigate.destination_zone = "other-zone"
            return 200, encoded(result)

        with endpoint(reply) as (server, origin):
            adapter = self.adapter(origin, full=True, staged=True)
            admitted = await self.call(
                adapter,
                "request_skill",
                {
                    "taskName": "approach",
                    "taskRevision": "1",
                    "robotRevision": "1",
                    "stageName": "",
                    "request": {"navigate": {"destinationZone": "work-c1"}},
                },
            )
            key = admitted["operationKey"]
            recovered = await self.call(adapter, "retry_operation", {"idempotencyKey": key})
            self.assertIn("evidenceProjection", recovered)
            self.assertEqual(recovered["operationKey"], key)
            self.assertEqual(
                recovered["result"]["originalReceipt"]["executionId"],
                base64.b64encode(uid(20)).decode(),
            )
            changed = True
            refused = await self.call(adapter, "retry_operation", {"idempotencyKey": key})
            self.assertEqual(refused["error"], "ORIGINAL_REQUEST_MISMATCH")
            self.assertEqual([r["method"] for r in server.requests], ["POST", "GET", "GET"])

    async def test_legacy_large_result_limit_and_full_scope_check_are_preserved(self):
        result = wire.MissionResult(
            schema_version="engram.swarm-demo/result.v1",
            scope=SCOPE,
            found=True,
            summary=wire.MissionExecutionSummary(
                decision=wire.MissionDecisionContext(execution_id=uid(9)),
                latest_outcome=wire.MissionOutcomeContext(
                    observation_ids=[uid(1000 + i) for i in range(512)]
                ),
            ),
        )
        arguments = {
            "selector": {"executionId": base64.b64encode(uid(9)).decode()},
            "afterMissionSequence": "0",
            "maxItems": 1,
        }
        with endpoint(lambda _request: (200, encoded(result))) as (server, origin):
            reply = await self.call(self.adapter(origin), "get_execution", arguments)
            self.assertEqual(reply["error"], "HTTP_RESPONSE_LIMIT")
            self.assertEqual(
                parse_qs(urlsplit(server.requests[0]["path"]).query)["maxResponseBytes"], ["7168"]
            )
        result.scope.mission_id = uid(90)
        with endpoint(lambda _request: (200, encoded(result))) as (_, origin):
            reply = await self.call(
                self.adapter(origin, full=True, staged=True), "get_execution", arguments
            )
            self.assertEqual(reply["error"], "HTTP_SCOPE_MISMATCH")

    async def test_context_uses_private_auth_generated_query_and_bounded_public_reply(self):
        with endpoint(lambda _request: (200, encoded(context()))) as (server, origin):
            adapter = self.adapter(origin)
            result = await self.call(
                adapter,
                "get_worker_context",
                {"afterTaskName": "", "expectedMissionSequence": "0", "maxTasks": 8},
            )
        self.assertEqual(result["context"]["missionSequence"], "5")
        self.assertEqual(result["unreconciledOperationKeys"], [])
        self.assertLessEqual(len(json.dumps(result).encode()), 8192)
        request = server.requests[0]
        self.assertEqual(request["headers"]["Authorization"], "Bearer " + TOKEN)
        self.assertEqual(request["headers"]["Origin"], origin)
        parsed = urlsplit(request["path"])
        self.assertEqual(
            parsed.path, "/v0/swarm/missions/00000000-0000-7000-8000-000000000003/context"
        )
        self.assertEqual(parse_qs(parsed.query)["maxResponseBytes"], ["7168"])
        self.assertNotIn("missionId", parse_qs(parsed.query))
        self.assertNotIn(TOKEN, json.dumps(result))
        self.assertEqual(
            {t.name for t in adapter.tools()},
            {"get_worker_context", "get_execution", "request_skill", "retry_operation"},
        )

    async def test_skill_saves_exact_generated_intent_before_post_and_keeps_identity(self):
        payloads = []

        def reply(request):
            self.assertEqual(request["method"], "POST")
            self.assertEqual(len(list(self.directory.glob("*.json"))), 1)
            intent = json_format.Parse(request["body"], wire.WorkerIntent())
            payloads.append(intent)
            return 202, encoded(
                wire.IntentReceipt(
                    idempotency_key=intent.idempotency_key,
                    intent_sha256=b"i" * 32,
                    mission_id=SCOPE.mission_id,
                    event_cursor=6,
                    execution_id=uid(20),
                    decision_id=uid(21),
                )
            )

        with endpoint(reply) as (server, origin):
            adapter = self.adapter(origin)
            result = await self.call(
                adapter,
                "request_skill",
                {
                    "taskName": "move-first",
                    "taskRevision": "2",
                    "robotRevision": "3",
                    "request": {"navigate": {"destinationZone": "work-c1"}},
                },
            )
        self.assertEqual(result["receipt"]["eventCursor"], "6")
        intent = payloads[0]
        self.assertEqual(intent.mission_id, SCOPE.mission_id)
        self.assertEqual(intent.skill.robot_id, uid(5))
        self.assertEqual(
            {r.aggregate: r.revision for r in intent.expected_revisions},
            {"task.move-first": 2, "robot.00000000-0000-7000-8000-000000000005": 3},
        )
        self.assertEqual(UUID(intent.idempotency_key).version, 7)
        self.assertEqual(result["operationKey"], intent.idempotency_key)
        self.assertEqual(server.requests[0]["headers"]["Idempotency-Key"], intent.idempotency_key)
        self.assertNotIn(TOKEN, next(self.directory.glob("*.json")).read_text())

    async def test_202_denial_and_original_key_recovery_preserve_the_exact_receipt(self):
        original, receipt = wire.WorkerIntent(), wire.IntentReceipt()

        def reply(request):
            if request["method"] == "POST":
                json_format.Parse(request["body"], original)
                receipt.CopyFrom(
                    wire.IntentReceipt(
                        idempotency_key=original.idempotency_key,
                        intent_sha256=b"i" * 32,
                        mission_id=SCOPE.mission_id,
                        decision_id=uid(21),
                        error=wire.Error(
                            code=wire.ERROR_CODE_SCOPE_DENIED,
                            correlation_id=uid(70),
                            reason="SIMULATION_DECISION_NOT_EXECUTABLE",
                        ),
                    )
                )
                return 202, encoded(receipt)
            return 200, encoded(
                wire.MissionResult(
                    schema_version="engram.swarm-demo/result.v1",
                    scope=SCOPE,
                    found=True,
                    original_receipt=receipt,
                    original_intent=original,
                )
            )

        with endpoint(reply) as (server, origin):
            adapter = self.adapter(origin)
            proposed = await self.call(
                adapter,
                "request_skill",
                {
                    "taskName": "move-first",
                    "taskRevision": "2",
                    "robotRevision": "3",
                    "request": {"navigate": {"destinationZone": "work-c1"}},
                },
            )
            retained = await self.call(
                adapter, "retry_operation", {"idempotencyKey": proposed["operationKey"]}
            )
        expected = json.loads(encoded(receipt))
        self.assertEqual(proposed, {"receipt": expected, "operationKey": original.idempotency_key})
        self.assertEqual(retained["result"]["originalReceipt"], expected)
        self.assertEqual(expected["error"]["code"], "ERROR_CODE_SCOPE_DENIED")
        self.assertEqual(expected["executionId"], "")
        self.assertEqual([request["method"] for request in server.requests], ["POST", "GET"])

    async def test_lost_response_recovers_original_key_after_restart_then_exact_retry_only(self):
        posts = []
        visible = False

        def reply(request):
            nonlocal visible
            if request["method"] == "POST":
                posts.append(request["body"])
                intent = json_format.Parse(request["body"], wire.WorkerIntent())
                if len(posts) == 1:
                    return 0, b""  # Actual TCP response loss, before fixture publication.
                visible = True
                return 202, encoded(
                    wire.IntentReceipt(
                        idempotency_key=intent.idempotency_key,
                        intent_sha256=b"i" * 32,
                        mission_id=SCOPE.mission_id,
                        execution_id=uid(20),
                    )
                )
            query = parse_qs(urlsplit(request["path"]).query)
            original = json_format.Parse(posts[0], wire.WorkerIntent())
            self.assertEqual(query["idempotencyKey"], [original.idempotency_key])
            result = wire.MissionResult(
                schema_version="engram.swarm-demo/result.v1", scope=SCOPE, found=visible
            )
            if visible:
                result.original_intent.CopyFrom(original)
                result.original_receipt.CopyFrom(
                    wire.IntentReceipt(
                        idempotency_key=original.idempotency_key,
                        mission_id=SCOPE.mission_id,
                        intent_sha256=b"i" * 32,
                        execution_id=uid(20),
                    )
                )
            return 200, encoded(result)

        args = {
            "taskName": "move-first",
            "taskRevision": "2",
            "robotRevision": "3",
            "request": {"navigate": {"destinationZone": "work-c1"}},
        }
        with endpoint(reply) as (server, origin):
            lost = await self.call(self.adapter(origin), "request_skill", args)
            self.assertEqual(lost["error"], "HTTP_UNAVAILABLE")
            key = lost["operationKey"]
            restarted = self.adapter(origin, bearer_token="cd" * 32)
            repeated = await self.call(restarted, "request_skill", args, call_id="new-model-call")
            self.assertEqual(repeated["operationKey"], key)
            self.assertEqual(len(posts), 1)
            conflict = await self.call(restarted, "request_skill", {**args, "taskRevision": "99"})
            self.assertEqual(conflict["error"], "IDEMPOTENCY_CONFLICT")
            result = await self.call(restarted, "retry_operation", {"idempotencyKey": key})
            self.assertEqual(result["receipt"]["idempotencyKey"], key)
            self.assertEqual(posts, [posts[0], posts[0]])
            retained = next(self.directory.glob("*.json")).read_bytes()
            again = await self.call(restarted, "retry_operation", {"idempotencyKey": key})
            self.assertTrue(again["result"]["found"])
            self.assertEqual(len(posts), 2)
            self.assertEqual(next(self.directory.glob("*.json")).read_bytes(), retained)
            self.assertEqual([r["method"] for r in server.requests], ["POST", "GET", "POST", "GET"])

    async def test_retained_generation_recovers_original_key_without_reposting(self):
        original = wire.WorkerIntent()
        visible = True

        def reply(request):
            if request["method"] == "POST":
                json_format.Parse(request["body"], original)
                return 0, b""  # The request may have committed before response loss.
            result = wire.MissionResult(
                schema_version="engram.swarm-demo/result.v1", scope=SCOPE, found=visible
            )
            if visible:
                result.original_intent.CopyFrom(original)
                result.original_receipt.CopyFrom(
                    wire.IntentReceipt(
                        idempotency_key=original.idempotency_key,
                        mission_id=SCOPE.mission_id,
                        intent_sha256=b"i" * 32,
                        execution_id=uid(20),
                    )
                )
            return 200, encoded(result)

        args = {
            "taskName": "move-first",
            "taskRevision": "2",
            "robotRevision": "3",
            "request": {"navigate": {"destinationZone": "work-c1"}},
        }
        with endpoint(reply) as (server, origin):
            lost = await self.call(self.adapter(origin), "request_skill", args)
            self.assertEqual(lost["error"], "HTTP_UNAVAILABLE")
            key = lost["operationKey"]
            saved = {p.name: p.read_bytes() for p in self.directory.iterdir()}
            restarted = self.adapter(
                origin, coordinator_generation=3, retained_generation_recovery=True
            )
            for call_id in ("call-one", "fresh-model-call"):
                repeated = await self.call(restarted, "request_skill", args, call_id=call_id)
                self.assertEqual(repeated, {"error": "OPERATION_UNRESOLVED", "operationKey": key})
            recovered = await self.call(restarted, "retry_operation", {"idempotencyKey": key})
            self.assertEqual(
                recovered["result"]["originalReceipt"]["executionId"],
                base64.b64encode(uid(20)).decode(),
            )
            original.expected_revisions[0].revision += 1
            changed = await self.call(restarted, "retry_operation", {"idempotencyKey": key})
            self.assertEqual(changed["error"], "ORIGINAL_REQUEST_MISMATCH")
            original.expected_revisions[0].revision -= 1
            visible = False
            missing = await self.call(restarted, "retry_operation", {"idempotencyKey": key})
            self.assertEqual(missing, {"error": "STALE_OPERATION_GENERATION", "operationKey": key})
            self.assertEqual([r["method"] for r in server.requests], ["POST", "GET", "GET", "GET"])
            self.assertEqual({p.name: p.read_bytes() for p in self.directory.iterdir()}, saved)

    async def test_retained_generation_keeps_full_binding_and_canonical_journal_checks(self):
        args = {
            "taskName": "move-first",
            "taskRevision": "2",
            "robotRevision": "3",
            "stageName": "",
            "request": {"navigate": {"destinationZone": "work-c1"}},
        }
        with endpoint(lambda _r: (0, b"")) as (server, origin):
            await self.call(self.adapter(origin, full=True, staged=True), "request_skill", args)
            path = next(self.directory.glob("*.json"))
            saved = path.read_bytes()
            record = json.loads(saved)
            configurations = [
                {"actor_id": uid(99)},
                {"robot_id": uid(99)},
                {"role": "supervisor"},
                {
                    "scope": wire.Scope(
                        tenant_id=uid(1),
                        site_id=uid(2),
                        mission_id=uid(3),
                        run_id=uid(4),
                        purpose="other",
                    )
                },
                {"full": False},
                {"staged": False, "full": False},
                {"skill_operations": ("navigate",)},
                {"service_primary_ids": (uid(98),)},
                {"cooperative_primary_ids": (uid(98),)},
                {"retained_generation_recovery": 1},
            ]
            for changes in configurations:
                with self.subTest(changes=changes), self.assertRaises(MissionToolError):
                    self.adapter(
                        origin,
                        **{
                            **dict(
                                full=True,
                                staged=True,
                                coordinator_generation=3,
                                retained_generation_recovery=True,
                            ),
                            **changes,
                        },
                    )
            for generation in ("0", "03", "4", "18446744073709551616", 2, True):
                changed = {**record, "binding": {**record["binding"], "generation": generation}}
                path.write_text(json.dumps(changed))
                with self.subTest(generation=generation), self.assertRaises(MissionToolError):
                    self.adapter(
                        origin,
                        full=True,
                        staged=True,
                        coordinator_generation=3,
                        retained_generation_recovery=True,
                    )
            changed = {
                **record,
                "request": base64.b64encode(base64.b64decode(record["request"]) + b" ").decode(),
            }
            changed["request_sha256"] = hashlib.sha256(
                base64.b64decode(changed["request"])
            ).hexdigest()
            path.write_text(json.dumps(changed))
            with self.assertRaises(MissionToolError):
                self.adapter(
                    origin,
                    full=True,
                    staged=True,
                    coordinator_generation=3,
                    retained_generation_recovery=True,
                )
            path.write_bytes(saved)
            restarted = self.adapter(
                origin,
                full=True,
                staged=True,
                coordinator_generation=3,
                retained_generation_recovery=True,
            )
            fresh = await self.call(
                restarted,
                "request_skill",
                {**args, "taskRevision": "4"},
                call_id="new-current-work",
            )
            self.assertEqual(fresh["error"], "HTTP_UNAVAILABLE")
            self.assertNotEqual(fresh["operationKey"], record["key"])
            self.assertEqual(
                json.loads((self.directory / (fresh["operationKey"] + ".json")).read_bytes())[
                    "binding"
                ]["generation"],
                "3",
            )
            self.assertEqual(path.read_bytes(), saved)
            self.assertEqual(len(server.requests), 2)

    async def test_retained_generation_assignment_checks_original_receipt_digest(self):
        receipt = wire.IntentReceipt()

        def reply(request):
            if request["method"] == "POST":
                original = json_format.Parse(request["body"], wire.WorkerIntent())
                data = original.SerializeToString(deterministic=True)
                digest = hashlib.sha256(
                    b"ENGRAM\0SWARM_MISSION_REQUEST\0V1\0assign"
                    + len(data).to_bytes(8, "big")
                    + data
                ).digest()
                receipt.CopyFrom(
                    wire.IntentReceipt(
                        idempotency_key=original.idempotency_key,
                        mission_id=SCOPE.mission_id,
                        intent_sha256=digest,
                    )
                )
                return 0, b""
            return 200, encoded(
                wire.MissionResult(
                    schema_version="engram.swarm-demo/result.v1",
                    scope=SCOPE,
                    found=True,
                    original_receipt=receipt,
                )
            )

        with endpoint(reply) as (server, origin):
            saved = await self.call(
                self.adapter(origin, role="supervisor"),
                "request_assignment",
                {"taskName": "move-first", "taskRevision": "2", "robotRevision": "3"},
            )
            restarted = self.adapter(
                origin,
                role="supervisor",
                coordinator_generation=3,
                retained_generation_recovery=True,
            )
            args = {"idempotencyKey": saved["operationKey"]}
            result = await self.call(restarted, "retry_operation", args)
            self.assertTrue(result["result"]["found"])
            receipt.intent_sha256 = b"x" * 32
            refused = await self.call(restarted, "retry_operation", args)
            self.assertEqual(refused["error"], "ORIGINAL_REQUEST_MISMATCH")
            self.assertEqual([r["method"] for r in server.requests], ["POST", "GET", "GET"])

    async def test_retained_generation_plan_cannot_preview_accept_or_repost(self):
        def reply(request):
            intent = json_format.Parse(request["body"], wire.ConstructionPlanIntent())
            return 200, encoded(
                wire.ConstructionPlanCandidate(
                    scope=SCOPE,
                    intent_sha256=hashlib.sha256(
                        intent.SerializeToString(deterministic=True)
                    ).digest(),
                    proposed_plan=wire.ConstructionPlanAccepted(revision=1),
                )
            )

        args = {
            "expectedRevision": "0",
            "nodes": [{"taskName": "move-first", "dependsOn": [], "preferredWorkerNames": ["A1"]}],
        }
        with endpoint(reply) as (server, origin):
            config = dict(role="supervisor", full=True, staged=True, planning_enabled=True)
            proposed = await self.call(self.adapter(origin, **config), "propose_plan", args)
            key = proposed["operationKey"]
            saved = {p.name: p.read_bytes() for p in self.directory.iterdir()}
            restarted = self.adapter(
                origin, **config, coordinator_generation=3, retained_generation_recovery=True
            )
            for name, arguments in (
                ("propose_plan", args),
                ("accept_plan", {"idempotencyKey": key}),
                ("retry_operation", {"idempotencyKey": key}),
            ):
                result = await self.call(restarted, name, arguments)
                self.assertEqual(
                    result, {"error": "STALE_OPERATION_GENERATION", "operationKey": key}
                )
            self.assertEqual(len(server.requests), 1)
            self.assertEqual({p.name: p.read_bytes() for p in self.directory.iterdir()}, saved)

    async def test_unknown_enum_and_malformed_or_other_scope_replies_never_reach_model(self):
        unknown = context()
        unknown.tasks.add(task_name="move-first", assigned_robot_id=uid(5), state=999)
        wrong_scope = context()
        wrong_scope.scope.run_id = uid(99)
        other_robot = context()
        other_robot.tasks.add(task_name="other", assigned_robot_id=uid(99))
        duplicate = encoded(context()).replace(b"{", b'{"schemaVersion":"duplicate",', 1)
        for raw, expected in (
            (encoded(unknown), "INVALID_HTTP_RESPONSE"),
            (encoded(wrong_scope), "HTTP_SCOPE_MISMATCH"),
            (encoded(other_robot), "HTTP_SCOPE_MISMATCH"),
            (duplicate, "INVALID_HTTP_RESPONSE"),
            (b"x" * 7169, "HTTP_RESPONSE_LIMIT"),
        ):
            with (
                self.subTest(expected=expected),
                endpoint(lambda _r: (200, raw)) as (server, origin),
            ):
                result = await self.call(
                    self.adapter(origin),
                    "get_worker_context",
                    {"afterTaskName": "", "expectedMissionSequence": "0", "maxTasks": 8},
                )
                self.assertEqual(result, {"error": expected})
                self.assertEqual(len(server.requests), 1)

    async def test_get_execution_is_read_only_even_for_absent_own_key(self):
        with endpoint(
            lambda _r: (
                200,
                encoded(
                    wire.MissionResult(
                        schema_version="engram.swarm-demo/result.v1", scope=SCOPE, found=False
                    )
                ),
            )
        ) as (server, origin):
            result = await self.call(
                self.adapter(origin),
                "get_execution",
                {
                    "selector": {"idempotencyKey": str(UUID(bytes=uid(7)))},
                    "afterMissionSequence": "0",
                    "maxItems": 8,
                },
            )
            self.assertFalse(result["result"]["found"])
            self.assertEqual([r["method"] for r in server.requests], ["GET"])
            self.assertEqual(list(self.directory.iterdir()), [])

    async def test_closed_tools_reject_identity_authority_and_invalid_revision_before_http(self):
        with endpoint(lambda _r: (200, encoded(context()))) as (server, origin):
            adapter = self.adapter(origin)
            args = {
                "taskName": "move-first",
                "taskRevision": "2",
                "robotRevision": "3",
                "request": {"park": {"parkingZone": "work-c1"}},
            }
            for name, value in (
                ("actorId", "forged"),
                ("robotId", "forged"),
                ("policy", "ALLOW"),
                ("clock", 999),
                ("missionId", "forged"),
                ("session", TOKEN),
            ):
                with self.subTest(name=name):
                    result = await self.call(adapter, "request_skill", {**args, name: value})
                    self.assertEqual(result, {"error": "INVALID_ARGUMENT"})
            result = await self.call(
                adapter, "request_skill", {**args, "taskRevision": "18446744073709551616"}
            )
            self.assertEqual(result, {"error": "INVALID_ARGUMENT"})
            self.assertEqual(server.requests, [])
            self.assertEqual(list(self.directory.iterdir()), [])

    async def test_fsync_failure_prevents_post_and_journal_scope_survives_token_rotation(self):
        with endpoint(
            lambda _r: (
                503,
                encoded(
                    wire.Error(
                        code=wire.ERROR_CODE_DEPENDENCY_FAILED,
                        correlation_id=uid(70),
                        reason="PRIVATE_DIAGNOSTIC",
                    )
                ),
            )
        ) as (server, origin):
            adapter = self.adapter(origin)
            args = {
                "taskName": "move-first",
                "taskRevision": "2",
                "robotRevision": "3",
                "request": {"navigate": {"destinationZone": "work-c1"}},
            }
            with patch("os.fsync", side_effect=OSError("private path and credential")):
                result = await self.call(adapter, "request_skill", args)
            self.assertEqual(result["error"], "JOURNAL_UNAVAILABLE")
            self.assertIn("operationKey", result)
            self.assertEqual(server.requests, [])
            self.adapter(origin, bearer_token="cd" * 32)
            for changed in (
                {"actor_id": uid(99)},
                {"coordinator_generation": 3},
                {"robot_id": uid(99)},
                {"role": "supervisor"},
            ):
                with self.subTest(changed=changed), self.assertRaises(MissionToolError):
                    self.adapter(origin, **changed)
            retained = next(self.directory.glob("*.json"))
            self.assertEqual(retained.stat().st_mode & 0o777, 0o600)
            original = retained.read_bytes()
            retained.chmod(0o644)
            with self.assertRaises(MissionToolError):
                self.adapter(origin)
            retained.chmod(0o600)
            retained.unlink()
            retained.symlink_to(self.directory / "missing")
            with self.assertRaises(MissionToolError):
                self.adapter(origin)
            retained.unlink()
            retained.write_bytes(original)
            retained.chmod(0o600)
            link = self.directory / "linked"
            os.link(retained, link)
            with self.assertRaises(MissionToolError):
                self.adapter(origin)
            link.unlink()

    async def test_network_deadline_and_refusal_keep_key_without_blind_retries_or_error_leaks(self):
        def reply(_request):
            return 429, encoded(
                wire.Error(
                    code=wire.ERROR_CODE_RATE_LIMITED,
                    reason="PRIVATE_RAW_TOKEN_" + TOKEN,
                    retryable=True,
                    correlation_id=uid(70),
                )
            )

        args = {
            "taskName": "move-first",
            "taskRevision": "2",
            "robotRevision": "3",
            "request": {"navigate": {"destinationZone": "work-c1"}},
        }
        with endpoint(reply) as (server, origin):
            result = await self.call(self.adapter(origin), "request_skill", args)
            self.assertEqual(result["error"], "ERROR_CODE_RATE_LIMITED")
            public = wire.Error(
                code=wire.ERROR_CODE_RATE_LIMITED, retryable=True, correlation_id=uid(70)
            )
            self.assertEqual(result["errorDetail"], json.loads(encoded(public)))
            self.assertIn("operationKey", result)
            self.assertNotIn(TOKEN, json.dumps(result))
            self.assertEqual(len(server.requests), 1)
        release = threading.Event()

        def delayed(_request):
            release.wait(1)
            return 200, encoded(context())

        with endpoint(delayed) as (server, origin):
            try:
                result = await self.call(
                    self.adapter(origin, timeout_seconds=0.03),
                    "get_worker_context",
                    {"afterTaskName": "", "expectedMissionSequence": "0", "maxTasks": 8},
                )
                self.assertEqual(result, {"error": "HTTP_UNAVAILABLE"})
                self.assertEqual(len(server.requests), 1)
            finally:
                release.set()

    async def test_actual_codex_boundary_fixture_accepts_closed_recovery_tool_without_secrets(self):
        from tests.swarm.agents.test_codex_driver import BINARY, provider

        original = None

        def reply(request):
            nonlocal original
            if request["method"] == "POST":
                original = json_format.Parse(request["body"], wire.WorkerIntent())
                return 202, encoded(
                    wire.IntentReceipt(
                        idempotency_key=original.idempotency_key,
                        mission_id=SCOPE.mission_id,
                        intent_sha256=b"i" * 32,
                    )
                )
            return 200, encoded(
                wire.MissionResult(
                    schema_version="engram.swarm-demo/result.v1",
                    scope=SCOPE,
                    found=True,
                    original_intent=original,
                    original_receipt=wire.IntentReceipt(
                        idempotency_key=original.idempotency_key,
                        mission_id=SCOPE.mission_id,
                        intent_sha256=b"i" * 32,
                    ),
                )
            )

        with endpoint(reply) as (server, origin):
            adapter = self.adapter(origin)
            saved = await self.call(
                adapter,
                "request_skill",
                {
                    "taskName": "move-first",
                    "taskRevision": "2",
                    "robotRevision": "3",
                    "request": {"navigate": {"destinationZone": "work-c1"}},
                },
            )
            with provider(
                tool="retry_operation", arguments={"idempotencyKey": saved["operationKey"]}
            ) as (model_fixture, url):
                result = await CodexDriver.boundary_fixture(binary=BINARY, fixture_url=url).run(
                    goal="Read the recorded synthetic request through the explicit recovery tool.",
                    role="worker-c1",
                    tools=adapter.tools(),
                )
            self.assertEqual(result.receipt["classification"], "LOCAL_FORCED_TOOL_FIXTURE_NOT_LIVE")
            self.assertEqual(result.receipt["children_alive"], 0)
            self.assertEqual(len(result.receipt["tool_calls"]), 1)
            self.assertIsNone(result.receipt["tool_calls"][0]["error"])
            self.assertFalse(model_fixture.auth_present)
            self.assertNotIn(TOKEN, json.dumps(model_fixture.requests))
            self.assertNotIn(str(self.directory), json.dumps(model_fixture.requests))
            self.assertEqual([r["method"] for r in server.requests], ["POST", "GET"])
            if evidence := os.environ.get("ENGRAM_MISSION_TOOL_EVIDENCE_DIR"):
                (Path(evidence) / "codex-boundary.json").write_text(
                    json.dumps(
                        {"receipt": result.receipt, "model_requests": model_fixture.requests}
                    )
                    + "\n"
                )

    async def test_supervisor_assignment_and_journal_exhaustion_are_bounded(self):
        def reply(request):
            if request["method"] == "GET":
                return 200, encoded(context())
            self.assertTrue(request["path"].endswith("/assignments:request"))
            original = json_format.Parse(request["body"], wire.WorkerIntent())
            self.assertEqual(original.WhichOneof("operation"), "assignment")
            self.assertEqual(original.assignment.robot_id, uid(5))
            return 202, encoded(
                wire.IntentReceipt(
                    idempotency_key=original.idempotency_key,
                    mission_id=SCOPE.mission_id,
                    intent_sha256=b"i" * 32,
                )
            )

        with endpoint(reply) as (server, origin):
            adapter = self.adapter(origin, role="supervisor")
            self.assertEqual(
                {t.name for t in adapter.tools()},
                {"get_mission_context", "get_execution", "request_assignment", "retry_operation"},
            )
            for number in range(128):
                result = await self.call(
                    adapter,
                    "request_assignment",
                    {"taskName": "move-first", "taskRevision": str(number), "robotRevision": "1"},
                    call_id=f"call-{number}",
                )
                self.assertIn("receipt", result)
            count = len(server.requests)
            result = await self.call(
                adapter,
                "request_assignment",
                {"taskName": "move-first", "taskRevision": "128", "robotRevision": "1"},
                call_id="overflow",
            )
            self.assertEqual(result, {"error": "JOURNAL_LIMIT"})
            self.assertEqual(len(server.requests), count)
            scoped = await self.call(
                adapter,
                "get_mission_context",
                {"afterTaskName": "", "expectedMissionSequence": "0", "maxTasks": 8},
            )
            self.assertEqual(len(scoped["unreconciledOperationKeys"]), 16)
            self.assertTrue(scoped["moreOperationKeys"])
            self.assertLessEqual(len(json.dumps(scoped).encode()), 8192)
            self.assertEqual(len(list(self.directory.iterdir())), 128)

    async def test_recovery_refuses_a_changed_original_intent_without_another_post(self):
        original = None

        def reply(request):
            nonlocal original
            if request["method"] == "POST":
                original = json_format.Parse(request["body"], wire.WorkerIntent())
                return 0, b""
            changed = wire.WorkerIntent()
            changed.CopyFrom(original)
            changed.expected_revisions[0].revision += 1
            return 200, encoded(
                wire.MissionResult(
                    schema_version="engram.swarm-demo/result.v1",
                    scope=SCOPE,
                    found=True,
                    original_intent=changed,
                    original_receipt=wire.IntentReceipt(
                        idempotency_key=original.idempotency_key,
                        mission_id=SCOPE.mission_id,
                        intent_sha256=b"i" * 32,
                    ),
                )
            )

        with endpoint(reply) as (server, origin):
            adapter = self.adapter(origin)
            first = await self.call(
                adapter,
                "request_skill",
                {
                    "taskName": "move-first",
                    "taskRevision": "2",
                    "robotRevision": "3",
                    "request": {"park": {"parkingZone": "work-c1"}},
                },
            )
            result = await self.call(
                adapter, "retry_operation", {"idempotencyKey": first["operationKey"]}
            )
            self.assertEqual(
                result,
                {"error": "ORIGINAL_REQUEST_MISMATCH", "operationKey": first["operationKey"]},
            )
            self.assertEqual([r["method"] for r in server.requests], ["POST", "GET"])

    async def test_configuration_and_nonregular_or_oversized_journals_fail_closed(self):
        for origin in (
            "https://127.0.0.1:1234",
            "http://localhost:1234",
            "http://user@127.0.0.1:1234",
            "http://127.0.0.1:1234/path",
            "http://127.0.0.1:1234?token=x",
        ):
            with self.subTest(origin=origin), self.assertRaises(MissionToolError):
                self.adapter(origin)
        self.directory.chmod(0o755)
        with self.assertRaises(MissionToolError):
            self.adapter("http://127.0.0.1:1234")
        self.directory.chmod(0o700)
        name = self.directory / (str(UUID(bytes=uid(7))) + ".json")
        os.mkfifo(name, 0o600)
        with self.assertRaises(MissionToolError):
            self.adapter("http://127.0.0.1:1234")
        name.unlink()
        name.write_bytes(b"x" * 32769)
        name.chmod(0o600)
        with self.assertRaises(MissionToolError):
            self.adapter("http://127.0.0.1:1234")

    async def test_post_revalidation_refuses_fifo_replacement_without_post(self):
        child_directory = os.environ.get("ENGRAM_SWARM_FIFO_CHILD_DIRECTORY")
        if child_directory is None:
            process = await asyncio.create_subprocess_exec(
                sys.executable,
                __file__,
                "MissionToolsTests.test_post_revalidation_refuses_fifo_replacement_without_post",
                env={**os.environ, "ENGRAM_SWARM_FIFO_CHILD_DIRECTORY": str(self.directory)},
                stdout=asyncio.subprocess.PIPE,
                stderr=asyncio.subprocess.PIPE,
            )
            pending = asyncio.create_task(process.communicate())
            timed_out = False
            try:
                stdout, stderr = await asyncio.wait_for(asyncio.shield(pending), 3)
            except TimeoutError:
                timed_out = True
                process.kill()
                stdout, stderr = await pending
            finally:
                if process.returncode is None:
                    process.kill()
                    await process.wait()
            if evidence := os.environ.get("ENGRAM_MISSION_TOOL_EVIDENCE_DIR"):
                directory = Path(evidence)
                (directory / "fifo-child.stdout").write_bytes(stdout)
                (directory / "fifo-child.stderr").write_bytes(stderr)
                (directory / "fifo-child.json").write_text(
                    json.dumps({"exit_code": process.returncode, "timed_out": timed_out}) + "\n"
                )
            self.assertFalse(
                timed_out, "FIFO replacement blocked the owned child: " + stdout.decode()
            )
            self.assertEqual(process.returncode, 0, stderr.decode())
            return

        self.directory = Path(child_directory)
        replaced = []
        decode = mission_tools._decode

        def replace_after_read(raw):
            record = decode(raw)
            if (
                isinstance(record, dict)
                and record.get("schema") == "engram.swarm-demo/tool-operation.v1"
            ):
                path = self.directory / (record["key"] + ".json")
                if evidence := os.environ.get("ENGRAM_MISSION_TOOL_EVIDENCE_DIR"):
                    (Path(evidence) / "fifo-original-operation.json").write_bytes(raw)
                path.unlink()
                os.mkfifo(path, 0o600)
                replaced.append(record["key"])
                print(
                    json.dumps({"replacement": "FIFO", "operationKey": record["key"]}), flush=True
                )
            return record

        with endpoint(lambda _request: (500, b"unexpected POST")) as (server, origin):
            adapter = self.adapter(origin)
            with patch.object(mission_tools, "_decode", side_effect=replace_after_read):
                result = await self.call(
                    adapter,
                    "request_skill",
                    {
                        "taskName": "move-first",
                        "taskRevision": "2",
                        "robotRevision": "3",
                        "request": {"navigate": {"destinationZone": "work-c1"}},
                    },
                )
            self.assertEqual(len(replaced), 1)
            self.assertEqual(
                result, {"error": "INVALID_OPERATION_JOURNAL", "operationKey": replaced[0]}
            )
            self.assertTrue(
                stat.S_ISFIFO((self.directory / (replaced[0] + ".json")).stat().st_mode)
            )
            self.assertEqual(server.requests, [])
            print(json.dumps({"result": result, "http_requests": len(server.requests)}), flush=True)

    async def test_concurrent_identical_model_calls_allocate_only_one_original_request(self):
        def reply(request):
            original = json_format.Parse(request["body"], wire.WorkerIntent())
            return 202, encoded(
                wire.IntentReceipt(
                    idempotency_key=original.idempotency_key,
                    mission_id=SCOPE.mission_id,
                    intent_sha256=b"i" * 32,
                )
            )

        with endpoint(reply) as (server, origin):
            adapter = self.adapter(origin)
            args = {
                "taskName": "move-first",
                "taskRevision": "2",
                "robotRevision": "3",
                "request": {"navigate": {"destinationZone": "work-c1"}},
            }
            results = await asyncio.gather(
                *(self.call(adapter, "request_skill", args, call_id=f"call-{n}") for n in range(4))
            )
            self.assertEqual(len({result["operationKey"] for result in results}), 1)
            self.assertEqual(len(server.requests), 1)
            self.assertEqual(len(list(self.directory.iterdir())), 1)

    async def test_journal_rejects_changed_exact_request_bytes_even_with_same_arguments(self):
        with endpoint(
            lambda _r: (
                503,
                encoded(wire.Error(code=wire.ERROR_CODE_DEPENDENCY_FAILED, correlation_id=uid(70))),
            )
        ) as (_, origin):
            await self.call(
                self.adapter(origin),
                "request_skill",
                {
                    "taskName": "move-first",
                    "taskRevision": "2",
                    "robotRevision": "3",
                    "request": {"navigate": {"destinationZone": "work-c1"}},
                },
            )
            path = next(self.directory.glob("*.json"))
            record = json.loads(path.read_bytes())
            body = json.loads(base64.b64decode(record["request"]))
            body["expectedRevisions"].reverse()
            changed = json.dumps(body, sort_keys=True, separators=(",", ":")).encode()
            record["request"] = base64.b64encode(changed).decode()
            path.write_text(json.dumps(record))
            with self.assertRaises(MissionToolError):
                self.adapter(origin)

    async def test_output_limit_retains_original_operation_key_after_accepted_post(self):
        def reply(request):
            original = json_format.Parse(request["body"], wire.WorkerIntent())
            receipt = wire.IntentReceipt(
                idempotency_key=original.idempotency_key,
                mission_id=SCOPE.mission_id,
                intent_sha256=b"i" * 32,
            )
            receipt.revisions.add(aggregate="😀" * 1000, revision=2)
            raw = json.dumps(
                json_format.MessageToDict(receipt, always_print_fields_with_no_presence=True),
                ensure_ascii=False,
            ).encode()
            return 202, raw

        with endpoint(reply) as (server, origin):
            result = await self.call(
                self.adapter(origin),
                "request_skill",
                {
                    "taskName": "move-first",
                    "taskRevision": "2",
                    "robotRevision": "3",
                    "request": {"navigate": {"destinationZone": "work-c1"}},
                },
            )
            self.assertEqual(result["error"], "TOOL_OUTPUT_LIMIT")
            key = json.loads(next(self.directory.glob("*.json")).read_bytes())["key"]
            self.assertEqual(result["operationKey"], key)
            self.assertEqual(len(server.requests), 1)


if __name__ == "__main__":
    unittest.main()
