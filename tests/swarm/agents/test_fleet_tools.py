"""Public model tools over synthetic HTTP; these tests do not claim LIVE effects."""

import base64
import json
import unittest
from uuid import UUID

from google.protobuf import json_format
from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.agents.mission_tools import MissionToolError
from tools.swarm.launch import BackendRun, LaunchError, NativeRun, new_identity
from tests.swarm.agents import test_mission_tools as fixture

SCOPE, encoded, endpoint, uid = fixture.SCOPE, fixture.encoded, fixture.endpoint, fixture.uid


class FleetToolsTests(unittest.IsolatedAsyncioTestCase):
    setUp = fixture.MissionToolsTests.setUp
    tearDown = fixture.MissionToolsTests.tearDown
    adapter = fixture.MissionToolsTests.adapter
    call = fixture.MissionToolsTests.call

    async def test_supervisor_selects_roster_worker_and_recovers_exact_assignment(self):
        originals = []

        def reply(request):
            original = json_format.Parse(request["body"], wire.WorkerIntent())
            originals.append(original)
            return 202, encoded(
                wire.IntentReceipt(
                    idempotency_key=original.idempotency_key,
                    mission_id=SCOPE.mission_id,
                    intent_sha256=b"i" * 32,
                )
            )

        roster = (uid(5), uid(7))
        with endpoint(reply) as (server, origin):
            adapter = self.adapter(origin, role="supervisor", assignment_robot_ids=roster)
            for index, robot in enumerate(roster):
                args = {
                    "taskName": f"move-{index}",
                    "taskRevision": "2",
                    "robotRevision": str(3 + index),
                    "robotId": base64.b64encode(robot).decode(),
                }
                result = await self.call(adapter, "request_assignment", args, f"call-{index}")
                self.assertIn("receipt", result)
                original = originals[-1]
                self.assertEqual(original.assignment.robot_id, robot)
                self.assertEqual(
                    {item.aggregate: item.revision for item in original.expected_revisions},
                    {f"task.move-{index}": 2, f"robot.{UUID(bytes=robot)}": 3 + index},
                )
            restarted = self.adapter(origin, role="supervisor", assignment_robot_ids=roster)
            repeated = await self.call(restarted, "request_assignment", args, "fresh-call")
            self.assertEqual(repeated["error"], "OPERATION_UNRESOLVED")
            self.assertEqual(repeated["operationKey"], result["operationKey"])
            self.assertEqual(len(server.requests), 2)
            rejected = await self.call(
                restarted,
                "request_assignment",
                {**args, "robotId": base64.b64encode(uid(99)).decode()},
            )
            self.assertEqual(rejected, {"error": "INVALID_ARGUMENT"})
            self.assertEqual(len(server.requests), 2)
            with self.assertRaises(MissionToolError):
                self.adapter(origin, role="supervisor", assignment_robot_ids=(uid(5), uid(99)))

    async def test_worker_submits_configured_named_construction_skills(self):
        originals = []

        def reply(request):
            original = json_format.Parse(request["body"], wire.WorkerIntent())
            originals.append(original)
            return 202, encoded(
                wire.IntentReceipt(
                    idempotency_key=original.idempotency_key,
                    mission_id=SCOPE.mission_id,
                    intent_sha256=b"i" * 32,
                )
            )

        requests = (
            {"lift": {"targetName": "transport"}},
            {"pickup": {"partName": "solar-1-mast", "graspName": "mast-tool"}},
            {
                "place": {
                    "partName": "solar-1-mast",
                    "graspName": "mast-tool",
                    "destinationName": "solar-1-base",
                }
            },
        )
        with endpoint(reply) as (server, origin):
            args = {"taskName": "install-mast", "taskRevision": "2", "robotRevision": "3"}
            default = self.adapter(origin)
            self.assertEqual(
                await self.call(default, "request_skill", {**args, "request": requests[0]}),
                {"error": "INVALID_ARGUMENT"},
            )
            self.assertEqual(server.requests, [])
            operations = ("navigate", "park", "lift", "pickup", "place")
            adapter = self.adapter(origin, skill_operations=operations)
            for index, request in enumerate(requests):
                result = await self.call(
                    adapter, "request_skill", {**args, "request": request}, f"construction-{index}"
                )
                self.assertIn("receipt", result)
                self.assertEqual(originals[-1].skill.robot_id, uid(5))
                self.assertEqual(json_format.MessageToDict(originals[-1].skill.request), request)
            restarted = self.adapter(origin, skill_operations=operations)
            repeated = await self.call(
                restarted, "request_skill", {**args, "request": requests[-1]}, "fresh-call"
            )
            self.assertEqual(repeated["error"], "OPERATION_UNRESOLVED")
            self.assertEqual(repeated["operationKey"], result["operationKey"])
            self.assertEqual(len(server.requests), 3)
            self.assertEqual(
                await self.call(
                    adapter,
                    "request_skill",
                    {**args, "request": {"lift": {"targetName": "transport", "height": 5}}},
                ),
                {"error": "INVALID_ARGUMENT"},
            )
            with self.assertRaises(MissionToolError):
                self.adapter(origin)

    async def test_launcher_binds_each_worker_to_its_own_token_journal_and_installed_skills(self):
        identity = new_identity("fleet-tools-test", valid_for_seconds=300)
        initialized = wire.GatewayInitialize(scope=SCOPE)
        for name, request in (
            ("C1", wire.SkillRequest(navigate=wire.Navigate(destination_zone="work-c1"))),
            (
                "A1",
                wire.SkillRequest(pickup=wire.Pickup(part_name="mast", grasp_name="mast-grasp")),
            ),
        ):
            robot = next(member for member in identity["robots"] if member["name"] == name)
            initialized.skills.add().binding.CopyFrom(
                wire.SimulationSkillBinding(robot_id=UUID(robot["robot_id"]).bytes, request=request)
            )
        native = NativeRun(self.directory, self.directory, self.directory / "unused", identity)
        native.initialize = initialized.SerializeToString(deterministic=True)
        backend = BackendRun(native, database_url="", setup_url="")
        tokens = [f"{index + 1:064x}" for index in range(len(identity["robots"]))]
        backend._sessions = {"supervisor": "ab" * 32, "workers": tokens}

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
            backend.ready = {"origin": origin}
            a1 = next(member for member in identity["robots"] if member["name"] == "A1")
            worker = backend.mission_tools("worker", robot_name="A1")
            args = {
                "taskName": "pickup-mast",
                "taskRevision": "2",
                "robotRevision": "3",
                "request": {"pickup": {"partName": "mast", "graspName": "mast-grasp"}},
            }
            self.assertIn("receipt", await self.call(worker, "request_skill", args))
            self.assertEqual(server.requests[0]["headers"]["Authorization"], "Bearer " + tokens[3])
            submitted = json_format.Parse(server.requests[0]["body"], wire.WorkerIntent())
            self.assertEqual(submitted.skill.robot_id, UUID(a1["robot_id"]).bytes)
            restarted = backend.mission_tools("worker", robot_name="A1")
            self.assertEqual(
                (await self.call(restarted, "request_skill", args, "retry"))["error"],
                "OPERATION_UNRESOLVED",
            )
            with self.assertRaisesRegex(LaunchError, "WORKER_SKILL_UNAVAILABLE"):
                backend.mission_tools("worker", robot_name="C3")
            with self.assertRaisesRegex(LaunchError, "INVALID_MODEL_ROLE"):
                backend.mission_tools("worker", robot_name="unknown")
            supervisor = backend.mission_tools("supervisor")
            proposal = {
                "taskName": "pickup-mast",
                "taskRevision": "2",
                "robotRevision": "3",
                "robotId": base64.b64encode(UUID(a1["robot_id"]).bytes).decode(),
            }
            self.assertIn(
                "receipt", await self.call(supervisor, "request_assignment", proposal, "assign")
            )
            self.assertEqual(
                len(list(self.directory.glob("*/????????-????-7???-????-????????????.json"))), 2
            )

    async def test_bad_rosters_and_unsupported_skill_configuration_are_rejected(self):
        with endpoint(lambda _request: (500, b"")) as (server, origin):
            for changes in (
                {"assignment_robot_ids": (uid(5),)},
                {"role": "supervisor", "assignment_robot_ids": ()},
                {"role": "supervisor", "assignment_robot_ids": (uid(5), uid(5))},
                {"role": "supervisor", "assignment_robot_ids": (b"not-a-uuid",)},
                {"role": "supervisor", "assignment_robot_ids": "not-a-roster"},
                {"skill_operations": ()},
                {"skill_operations": ("teleport",)},
                {"skill_operations": ("pickup", "pickup")},
                {"skill_operations": "pickup"},
            ):
                with self.subTest(changes=changes), self.assertRaises(MissionToolError):
                    self.adapter(origin, **changes)
            self.assertEqual(server.requests, [])
            self.assertEqual(list(self.directory.iterdir()), [])

    async def test_activity_accepts_bounded_fleet_counts_without_mission_mutation(self):
        native = NativeRun(self.directory, self.directory, self.directory / "unused", {})
        backend = BackendRun(native, database_url="", setup_url="")
        for count in (0, 1, 4, 2, 0):
            backend.model_activity(count)
            self.assertEqual(
                json.loads((self.directory / "model-activity.json").read_bytes()), count
            )
        for count in (-1, 5, True, 1.0, "2"):
            with self.assertRaisesRegex(LaunchError, "INVALID_MODEL_ACTIVITY"):
                backend.model_activity(count)
        self.assertEqual(json.loads((self.directory / "model-activity.json").read_bytes()), 0)


if __name__ == "__main__":
    unittest.main()
