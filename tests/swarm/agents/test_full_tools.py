"""Full-profile tool intents over actual loopback HTTP, not owner or LIVE proof."""

import base64
import json
import unittest
from google.protobuf import json_format
from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.agents.mission_tools import MissionToolError, _parse
from engram_swarm.agents.fleet import _worker_actionable
from tests.swarm.agents import test_mission_tools as fixture


class FullToolsTests(unittest.IsolatedAsyncioTestCase):
    setUp = fixture.MissionToolsTests.setUp
    tearDown = fixture.MissionToolsTests.tearDown
    adapter = fixture.MissionToolsTests.adapter
    call = fixture.MissionToolsTests.call

    async def test_full_service_empty_stage_is_v1_and_original_retry_is_retained(self):
        originals = []

        def reply(request):
            original = json_format.Parse(request["body"], wire.WorkerIntent())
            originals.append(original)
            return 202, fixture.encoded(
                wire.IntentReceipt(
                    idempotency_key=original.idempotency_key,
                    mission_id=fixture.SCOPE.mission_id,
                    intent_sha256=b"i" * 32,
                )
            )

        with fixture.endpoint(reply) as (server, origin):
            adapter = self.adapter(
                origin,
                full=True,
                staged=True,
                skill_operations=("navigate", "battery_exchange", "inspect"),
            )
            args = dict(
                taskName="service-battery",
                taskRevision="2",
                robotRevision="3",
                stageName="",
                request={
                    "batteryExchange": {
                        "recipientRobotId": base64.b64encode(fixture.uid(7)).decode(),
                        "replacementPackName": "pack-spare-1",
                        "depletedCradleName": "depleted-1",
                    }
                },
            )
            result = await self.call(adapter, "request_skill", args)
            self.assertIn("receipt", result)
            self.assertEqual(originals[-1].schema_version, "engram.swarm-demo/intent.v1")
            reopened = self.adapter(
                origin,
                full=True,
                staged=True,
                skill_operations=("navigate", "battery_exchange", "inspect"),
            )
            retry = await self.call(reopened, "request_skill", args, "fresh-call")
            self.assertEqual(retry["error"], "OPERATION_UNRESOLVED")
            self.assertEqual(retry["operationKey"], result["operationKey"])
            self.assertEqual(len(server.requests), 1)

    def test_older_omitted_defaults_parse_but_wrong_json_types_do_not(self):
        message = wire.MissionContext(
            schema_version="engram.swarm-demo/context.v1", scope=fixture.SCOPE, mission_sequence=1
        )
        value = json_format.MessageToDict(message)
        self.assertEqual(_parse(json.dumps(value).encode(), wire.MissionContext), message)
        value["missionSequence"] = 1
        with self.assertRaises(MissionToolError):
            _parse(json.dumps(value).encode(), wire.MissionContext)

    async def test_standalone_consent_is_limited_to_trusted_service_primary(self):
        originals = []

        def reply(request):
            value = json_format.Parse(request["body"], wire.WorkerIntent())
            originals.append(value)
            return 202, fixture.encoded(
                wire.IntentReceipt(
                    mission_id=fixture.SCOPE.mission_id,
                    idempotency_key=value.idempotency_key,
                    intent_sha256=b"i" * 32,
                )
            )

        with fixture.endpoint(reply) as (server, origin):
            adapter = self.adapter(
                origin,
                full=True,
                staged=True,
                service_primary_ids=(fixture.uid(7),),
                cooperative_primary_ids=(fixture.uid(8),),
            )
            args = dict(
                taskName="service-battery",
                taskRevision="2",
                robotRevision="3",
                stageName="",
                primaryRobotId=base64.b64encode(fixture.uid(8)).decode(),
            )
            self.assertEqual(
                await self.call(adapter, "consent_cooperative", args), {"error": "INVALID_ARGUMENT"}
            )
            self.assertEqual(server.requests, [])
            args["primaryRobotId"] = base64.b64encode(fixture.uid(7)).decode()
            result = await self.call(adapter, "consent_cooperative", args, "service-consent")
            self.assertIn("receipt", result)
            self.assertEqual(originals[-1].schema_version, "engram.swarm-demo/intent.v2")
            self.assertFalse(originals[-1].cooperative_consent.stage_name)
            retry = await self.call(adapter, "consent_cooperative", args, "new-call")
            self.assertEqual(retry["operationKey"], result["operationKey"])
            self.assertEqual(len(server.requests), 1)
            with self.assertRaises(MissionToolError):
                self.adapter(
                    origin,
                    full=True,
                    staged=True,
                    service_primary_ids=(fixture.uid(9),),
                    cooperative_primary_ids=(fixture.uid(8),),
                )

    async def test_full_inspection_requires_stage_and_service_peer_context_is_scoped(self):
        context = fixture.context()
        task = context.tasks.add(
            task_name="service-battery",
            assigned_robot_id=fixture.uid(7),
            state=wire.TASK_STATE_RESERVED,
        )
        skill = task.skills.add(
            robot_id=fixture.uid(7), partner_robot_id=fixture.uid(5), partner_robot_revision=3
        )
        skill.request.battery_exchange.recipient_robot_id = fixture.uid(5)
        skill.request.battery_exchange.replacement_pack_name = "pack-spare-1"
        skill.request.battery_exchange.depleted_cradle_name = "depleted-1"
        with fixture.endpoint(lambda _: (200, fixture.encoded(context))) as (server, origin):
            adapter = self.adapter(
                origin,
                full=True,
                staged=True,
                service_primary_ids=(fixture.uid(7),),
                skill_operations=("inspect",),
            )
            args = dict(
                taskName="solar-01",
                taskRevision="2",
                robotRevision="3",
                stageName="",
                request={"inspect": {"assemblyName": "solar-01"}},
            )
            self.assertEqual(
                await self.call(adapter, "request_skill", args), {"error": "INVALID_ARGUMENT"}
            )
            query = dict(afterTaskName="", expectedMissionSequence="0", maxTasks=1)
            result = await self.call(adapter, "get_worker_context", query)
            self.assertIn("context", result)
            public = result["context"]["tasks"][0]
            self.assertTrue(_worker_actionable(public, base64.b64encode(fixture.uid(5)).decode()))
            self.assertFalse(_worker_actionable(public, base64.b64encode(fixture.uid(7)).decode()))
            skill.partner_consent_current = True
            result = await self.call(adapter, "get_worker_context", query)
            self.assertTrue(
                _worker_actionable(
                    result["context"]["tasks"][0], base64.b64encode(fixture.uid(7)).decode()
                )
            )
            skill.partner_robot_id = fixture.uid(99)
            self.assertEqual(
                (await self.call(adapter, "get_worker_context", query))["error"],
                "HTTP_SCOPE_MISMATCH",
            )

    async def test_full_mode_is_explicit_and_only_planning_gets_larger_argument_budget(self):
        with fixture.endpoint(lambda _: (500, b"")) as (_, origin):
            with self.assertRaises(MissionToolError):
                self.adapter(origin, full=True)
            with self.assertRaises(MissionToolError):
                self.adapter(origin, staged=True, skill_operations=("battery_exchange",))
            adapter = self.adapter(
                origin, role="supervisor", full=True, staged=True, planning_enabled=True
            )
            tools = {t.name: t for t in adapter.tools()}
            self.assertEqual(tools["propose_plan"].max_argument_bytes, 32768)
            self.assertTrue(
                all(t.max_argument_bytes == 8192 for n, t in tools.items() if n != "propose_plan")
            )

    async def test_installed_app_server_uses_only_trusted_plan_argument_extension(self):
        from engram_swarm.agents.codex import CodexDriver, Tool
        from tests.swarm.agents.test_codex_driver import BINARY, provider

        calls = []

        async def handle(call):
            calls.append(call)
            return {"accepted": True}

        schema = {
            "type": "object",
            "properties": {"input": {"type": "string", "maxLength": 16000}},
            "required": ["input"],
            "additionalProperties": False,
        }
        for limit, expected in [(8192, 0), (32768, 1)]:
            with provider(tool="propose_plan", arguments={"input": "x" * 9000}) as (_, url):
                result = await CodexDriver.boundary_fixture(binary=BINARY, fixture_url=url).run(
                    goal="Exercise synthetic local planning input.",
                    role="supervisor",
                    tools=[
                        Tool(
                            "propose_plan",
                            "Preview synthetic plan.",
                            schema,
                            handle,
                            max_argument_bytes=limit,
                        )
                    ],
                )
            self.assertEqual(len(calls), expected)
            self.assertEqual(result.receipt["classification"], "LOCAL_FORCED_TOOL_FIXTURE_NOT_LIVE")

    async def test_full_plan_over_old_limit_is_retained_and_reopened_exactly(self):
        import hashlib

        originals = []

        def reply(request):
            intent = json_format.Parse(request["body"], wire.ConstructionPlanIntent())
            originals.append(intent.SerializeToString(deterministic=True))
            return 200, fixture.encoded(
                wire.ConstructionPlanCandidate(
                    scope=fixture.SCOPE,
                    intent_sha256=hashlib.sha256(originals[-1]).digest(),
                    proposed_plan=wire.ConstructionPlanAccepted(revision=1),
                )
            )

        args = {
            "expectedRevision": "0",
            "nodes": [
                {
                    "taskName": f"construction-installation-task-{i:02}",
                    "dependsOn": [f"construction-installation-task-{i - 1:02}"] if i else [],
                    "preferredWorkerNames": ["A1", "L1"],
                }
                for i in range(69)
            ],
        }
        self.assertGreater(len(json.dumps(args).encode()), 8192)
        with fixture.endpoint(reply) as (server, origin):
            adapter = self.adapter(
                origin, role="supervisor", full=True, staged=True, planning_enabled=True
            )
            first = await self.call(adapter, "propose_plan", args)
            self.assertEqual(first["proposedRevision"], "1")
            reopened = self.adapter(
                origin, role="supervisor", full=True, staged=True, planning_enabled=True
            )
            again = await self.call(reopened, "propose_plan", args, "another-call")
            self.assertEqual(again["operationKey"], first["operationKey"])
            self.assertTrue(all(original == originals[0] for original in originals))
            self.assertGreaterEqual(len(server.requests), 1)

    async def test_full_worker_retains_more_than_legacy128_originals(self):
        def reply(request):
            intent = json_format.Parse(request["body"], wire.WorkerIntent())
            return 202, fixture.encoded(
                wire.IntentReceipt(
                    mission_id=fixture.SCOPE.mission_id,
                    idempotency_key=intent.idempotency_key,
                    intent_sha256=b"i" * 32,
                )
            )

        with fixture.endpoint(reply) as (server, origin):
            adapter = self.adapter(origin, full=True, staged=True)
            for index in range(129):
                result = await self.call(
                    adapter,
                    "request_skill",
                    dict(
                        taskName=f"task-{index}",
                        taskRevision="2",
                        robotRevision="3",
                        stageName="navigate",
                        request={"navigate": {"destinationZone": "worksite"}},
                    ),
                    f"call-{index}",
                )
                self.assertIn("receipt", result)
            reopened = self.adapter(origin, full=True, staged=True)
            self.assertEqual(reopened._record_count, 1024)
            self.assertEqual(len(server.requests), 129)
