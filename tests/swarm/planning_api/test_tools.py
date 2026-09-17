"""Generated tool contract over synthetic TCP; owner coverage is routes.rs."""

import hashlib
import json
from pathlib import Path
import sys
import unittest
import yaml

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "agents"))
import test_mission_tools as fixture
from test_mission_tools import SCOPE, encoded, endpoint
from engram.demo.v1 import swarm_pb2 as wire
from google.protobuf import json_format


class PlanningToolsTests(unittest.IsolatedAsyncioTestCase):
    setUp = fixture.MissionToolsTests.setUp
    tearDown = fixture.MissionToolsTests.tearDown
    adapter = fixture.MissionToolsTests.adapter
    call = fixture.MissionToolsTests.call

    async def test_plan_preview_accept_and_lost_reply_reuse_exact_original_key(self):
        retained = None

        def reply(request):
            nonlocal retained
            if request["method"] == "GET":
                return 200, encoded(
                    wire.MissionResult(
                        schema_version="engram.swarm-demo/result.v1",
                        scope=SCOPE,
                        mission_sequence=4,
                        found=retained is not None,
                        original_receipt=retained,
                    )
                )
            intent = json_format.Parse(request["body"], wire.ConstructionPlanIntent())
            digest = hashlib.sha256(intent.SerializeToString(deterministic=True)).digest()
            if request["path"].endswith("plans:propose"):
                return 200, encoded(
                    wire.ConstructionPlanCandidate(
                        scope=SCOPE,
                        intent_sha256=digest,
                        proposed_plan=wire.ConstructionPlanAccepted(
                            revision=1,
                            nodes=[
                                wire.ConstructionPlanNode(
                                    task_name="long-task-" + str(n),
                                    depends_on=["dependency" + str(i) for i in range(16)],
                                    preferred_worker_names=["C1"],
                                )
                                for n in range(34)
                            ],
                        ),
                    )
                )
            self.assertTrue(request["path"].endswith(f"plans/{digest.hex()}:accept"))
            retained = wire.IntentReceipt(
                idempotency_key=intent.idempotency_key,
                intent_sha256=digest,
                mission_id=SCOPE.mission_id,
            )
            return 0, b""

        with endpoint(reply) as (server, origin):
            adapter = self.adapter(origin, role="supervisor", planning_enabled=True)
            proposal = {
                "expectedRevision": "0",
                "nodes": [{"taskName": "place", "dependsOn": [], "preferredWorkerNames": ["C1"]}],
            }
            preview = await self.call(adapter, "propose_plan", proposal)
            key = preview["operationKey"]
            result = await self.call(adapter, "accept_plan", {"idempotencyKey": key}, "accept")
            self.assertEqual(result["error"], "HTTP_UNAVAILABLE")
            restarted = self.adapter(origin, role="supervisor", planning_enabled=True)
            retry = await self.call(restarted, "retry_operation", {"idempotencyKey": key}, "retry")
            self.assertEqual(retry["operationKey"], key)
            self.assertEqual(retry["result"]["originalReceipt"]["idempotencyKey"], key)
            self.assertEqual(len([r for r in server.requests if r["method"] == "POST"]), 2)
            self.assertEqual(server.requests[0]["body"], server.requests[2]["body"])
            self.assertNotIn("nominalInputs", json.loads(server.requests[0]["body"]))

    async def test_retrying_preview_cannot_accept_without_accept_tool(self):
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

        with endpoint(reply) as (server, origin):
            adapter = self.adapter(origin, role="supervisor", planning_enabled=True)
            preview = await self.call(
                adapter,
                "propose_plan",
                {
                    "expectedRevision": "0",
                    "nodes": [
                        {"taskName": "place", "dependsOn": [], "preferredWorkerNames": ["C1"]}
                    ],
                },
            )
            retry = await self.call(
                adapter, "retry_operation", {"idempotencyKey": preview["operationKey"]}, "retry"
            )
            self.assertEqual(retry["error"], "PLAN_NOT_ACCEPT_REQUESTED")
            self.assertEqual(len(server.requests), 1)

    async def test_canonical_tools_do_not_advertise_native_only_lift(self):
        self.assertIn("lift", wire.SkillRequest.DESCRIPTOR.fields_by_name)
        with endpoint(lambda _request: (0, b"")) as (_, origin):
            adapter = self.adapter(origin, role="worker")
            tool = next(tool for tool in adapter.tools() if tool.name == "request_skill")
            branches = tool.input_schema["properties"]["request"]["oneOf"]
            self.assertEqual(
                {next(iter(branch["properties"])) for branch in branches}, {"navigate", "park"}
            )
            document = yaml.safe_load(
                (Path(__file__).resolve().parents[3] / "api/swarm-demo-v1.openapi.yaml").read_text()
            )
            self.assertEqual(
                set(document["components"]["schemas"]["SkillRequest"]["properties"]),
                {"navigate", "park"},
            )
