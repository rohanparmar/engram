"""Explicit staged model proposals retain their original scoped request bytes."""

import base64
import unittest

from google.protobuf import json_format
from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.agents.mission_tools import MissionToolError
from tests.swarm.agents import test_mission_tools as fixture


class StagedToolsTests(unittest.IsolatedAsyncioTestCase):
    setUp = fixture.MissionToolsTests.setUp
    tearDown = fixture.MissionToolsTests.tearDown
    adapter = fixture.MissionToolsTests.adapter
    call = fixture.MissionToolsTests.call

    async def test_partner_context_is_limited_to_exact_installed_primary_and_stage(self):
        context = fixture.context()
        task = context.tasks.add(task_name="install-panel", assigned_robot_id=fixture.uid(7))
        stage = task.stages.add(primary_robot_id=fixture.uid(7), partner_robot_id=fixture.uid(5))
        stage.definition.stage_name = "carry"
        task.skills.add(robot_id=fixture.uid(7), stage_name="carry")
        with fixture.endpoint(lambda _: (200, fixture.encoded(context))) as (_, origin):
            adapter = self.adapter(origin, staged=True, cooperative_primary_ids=(fixture.uid(7),))
            arguments = dict(afterTaskName="", expectedMissionSequence="0", maxTasks=8)
            valid = await self.call(adapter, "get_worker_context", arguments)
            self.assertIn("context", valid)
            task.skills[0].stage_name = "unrelated"
            self.assertEqual(
                await self.call(adapter, "get_worker_context", arguments),
                {"error": "HTTP_SCOPE_MISMATCH"},
            )
            task.skills[0].stage_name = "carry"
            stage.partner_robot_id = fixture.uid(99)
            self.assertEqual(
                await self.call(adapter, "get_worker_context", arguments),
                {"error": "HTTP_SCOPE_MISMATCH"},
            )

    async def test_staged_request_and_partner_consent_have_separate_retained_keys(self):
        originals = []

        def reply(request):
            value = json_format.Parse(request["body"], wire.WorkerIntent())
            originals.append(value)
            return 202, fixture.encoded(
                wire.IntentReceipt(
                    idempotency_key=value.idempotency_key,
                    mission_id=fixture.SCOPE.mission_id,
                    intent_sha256=b"i" * 32,
                )
            )

        configuration = dict(
            staged=True,
            cooperative_primary_ids=(fixture.uid(7),),
            skill_operations=("loaded_transport",),
        )
        with fixture.endpoint(reply) as (server, origin):
            adapter = self.adapter(origin, **configuration)
            args = dict(
                taskName="install-panel", stageName="carry", taskRevision="4", robotRevision="3"
            )
            proposal = {
                **args,
                "request": {
                    "loadedTransport": {
                        "partName": "panel",
                        "graspName": "panel.grasp.0",
                        "partnerRobotId": base64.b64encode(fixture.uid(7)).decode(),
                        "partnerGraspName": "panel.grasp.1",
                        "destinationZone": "stock-retreat",
                        "reverse": True,
                    }
                },
            }
            admitted = await self.call(adapter, "request_skill", proposal, "stage")
            self.assertIn("receipt", admitted)
            self.assertEqual(originals[-1].schema_version, "engram.swarm-demo/intent.v2")
            self.assertEqual(originals[-1].skill.stage_name, "carry")
            consent = {**args, "primaryRobotId": base64.b64encode(fixture.uid(7)).decode()}
            agreed = await self.call(adapter, "consent_cooperative", consent, "consent")
            self.assertIn("receipt", agreed)
            self.assertNotEqual(admitted["operationKey"], agreed["operationKey"])
            self.assertTrue(server.requests[-1]["path"].endswith("/cooperative:consent"))
            self.assertEqual(originals[-1].cooperative_consent.partner_robot_id, fixture.uid(5))
            restarted = self.adapter(origin, **configuration)
            repeated = await self.call(restarted, "consent_cooperative", consent, "retry")
            self.assertEqual(repeated["operationKey"], agreed["operationKey"])
            self.assertEqual(repeated["error"], "OPERATION_UNRESOLVED")
            self.assertEqual(len(server.requests), 2)
            bad = {**consent, "primaryRobotId": base64.b64encode(fixture.uid(99)).decode()}
            self.assertEqual(
                await self.call(adapter, "consent_cooperative", bad), {"error": "INVALID_ARGUMENT"}
            )
            with self.assertRaises(MissionToolError):
                self.adapter(
                    origin, **{**configuration, "cooperative_primary_ids": (fixture.uid(99),)}
                )


if __name__ == "__main__":
    unittest.main()
