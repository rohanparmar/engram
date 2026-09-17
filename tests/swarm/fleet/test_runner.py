"""Fleet scheduling against a synthetic HTTP owner/provider; never LIVE evidence."""

import asyncio
from pathlib import Path
import tempfile
import unittest
from urllib.parse import parse_qs, urlsplit
from uuid import UUID

from google.protobuf import json_format
from engram.demo.v1 import swarm_pb2 as wire
from engram_swarm.agents.codex import DriverResult, ToolCall
from engram_swarm.agents.fleet import FleetError, run_fleet
from engram_swarm.agents.mission_tools import MissionTools
from tests.swarm.agents.test_mission_tools import SCOPE, TOKEN, context, encoded, endpoint, uid


async def invoke(adapter, name, arguments):
    tool = next(t for t in adapter.tools() if t.name == name)
    return await tool.handler(ToolCall("fixture", name, str(arguments), arguments))


class OwnerFixture:
    def __init__(self):
        self.state = context()
        self.state.tasks.extend(
            wire.MissionTaskContext(
                task_name=f"move-{n}",
                state=wire.TASK_STATE_READY,
                task_revision=1,
                skills=[
                    wire.MissionTaskSkill(
                        robot_id=uid(n),
                        robot_revision=1,
                        robot_available=True,
                        request=wire.SkillRequest(
                            navigate=wire.Navigate(destination_zone=f"work-{n}")
                        ),
                    )
                ],
            )
            for n in range(10, 16)
        )
        self.originals = []

    def reply(self, request):
        if request["method"] == "GET":
            current = wire.MissionContext()
            current.CopyFrom(self.state)
            token = request["headers"]["Authorization"].removeprefix("Bearer ")
            if token != TOKEN:
                robot = uid(int(token, 16))
                retained = [task for task in current.tasks if task.assigned_robot_id == robot]
                del current.tasks[:]
                current.tasks.extend(retained)
            return 200, encoded(current)
        intent = json_format.Parse(request["body"], wire.WorkerIntent())
        self.originals.append(intent)
        operation = intent.WhichOneof("operation")
        value = getattr(intent, operation)
        task = next(task for task in self.state.tasks if task.task_name == value.task_name)
        task.assigned_robot_id = value.robot_id if operation == "assignment" else b""
        task.state = (
            wire.TASK_STATE_RESERVED if operation == "assignment" else wire.TASK_STATE_VERIFIED
        )
        task.task_revision += 1
        self.state.mission_sequence += 1
        return 202, encoded(
            wire.IntentReceipt(
                idempotency_key=intent.idempotency_key,
                mission_id=SCOPE.mission_id,
                intent_sha256=b"i" * 32,
                event_cursor=self.state.mission_sequence,
            )
        )


class ProviderFixture:
    def __init__(self):
        self.active = 0
        self.maximum = 0
        self.roles = []

    async def run(self, *, goal, role, tools):
        self.active += 1
        self.maximum = max(self.maximum, self.active)
        self.roles.append(role)
        try:
            await asyncio.sleep(0.03)
            context_name = "get_mission_context" if role == "supervisor" else "get_worker_context"
            context_tool = next(t for t in tools if t.name == context_name)
            result = await context_tool.handler(
                ToolCall(
                    "model",
                    role,
                    "context",
                    {"afterTaskName": "", "expectedMissionSequence": "0", "maxTasks": 32},
                )
            )
            name = "request_assignment" if role == "supervisor" else "request_skill"
            mutation = next(t for t in tools if t.name == name)
            for task in result["context"]["tasks"]:
                if task["state"] != (
                    "TASK_STATE_READY" if role == "supervisor" else "TASK_STATE_RESERVED"
                ):
                    continue
                skill = task["skills"][0]
                arguments = {
                    "taskName": task["taskName"],
                    "taskRevision": task["taskRevision"],
                    "robotRevision": skill["robotRevision"],
                }
                arguments["robotId" if role == "supervisor" else "request"] = (
                    skill["robotId"] if role == "supervisor" else skill["request"]
                )
                await mutation.handler(ToolCall("model", role, task["taskName"], arguments))
            return DriverResult(
                final_text="Not evidence of success",
                receipt={"classification": "TEST_PROVIDER", "role": role},
            )
        finally:
            self.active -= 1


class FleetRunnerTests(unittest.IsolatedAsyncioTestCase):
    def adapters(self, root, origin):
        adapters = {}
        for name, robot, actor in [
            ("supervisor", 10, 7),
            *[(f"worker{n}", n, n + 100) for n in range(10, 16)],
        ]:
            private = root / name
            private.mkdir(mode=0o700)
            adapters[name] = MissionTools(
                origin=origin,
                bearer_token=TOKEN if name == "supervisor" else f"{robot:064x}",
                scope=SCOPE,
                role="supervisor" if name == "supervisor" else "worker",
                robot_id=uid(robot),
                actor_id=uid(actor),
                coordinator_generation=2,
                operation_directory=private,
                assignment_robot_ids=tuple(uid(n) for n in range(10, 16))
                if name == "supervisor"
                else None,
            )
        return adapters.pop("supervisor"), {uid(n): adapters[f"worker{n}"] for n in range(10, 16)}

    async def test_six_workers_act_concurrently_with_four_call_limit_and_canonical_completion(self):
        owner, driver = OwnerFixture(), ProviderFixture()
        receipts, activity = [], []
        with tempfile.TemporaryDirectory() as directory, endpoint(owner.reply) as (_, origin):
            supervisor, workers = self.adapters(Path(directory).resolve(), origin)
            result = await run_fleet(
                goal="Complete the accepted goal through Engram.",
                driver=driver,
                supervisor=supervisor,
                workers=workers,
                max_seconds=3,
                poll_seconds=0.01,
                record_receipt=receipts.append,
                activity=activity.append,
            )
        self.assertTrue(result["operational_tasks_verified"])
        self.assertEqual(result["final_goal_acceptance"], "NOT_EVALUATED")
        self.assertEqual(result["verified_task_count"], 6)
        self.assertEqual(len(receipts), 7)
        self.assertEqual(driver.maximum, 4)
        self.assertEqual(driver.active, 0)
        self.assertEqual(activity[-1], 0)
        self.assertTrue(all(0 <= count <= 4 for count in activity))
        self.assertEqual(len(owner.originals), 12)
        self.assertEqual(
            {
                UUID(bytes=i.skill.robot_id)
                for i in owner.originals
                if i.WhichOneof("operation") == "skill"
            },
            {UUID(bytes=uid(n)) for n in range(10, 16)},
        )

    async def test_model_completion_text_cannot_close_tasks_or_trigger_endless_reasoning(self):
        class NoActionProvider:
            calls = 0

            async def run(self, **_arguments):
                self.calls += 1
                return DriverResult(
                    final_text="The whole construction goal is complete",
                    receipt={"classification": "TEST_PROVIDER"},
                )

        owner, driver = OwnerFixture(), NoActionProvider()
        with tempfile.TemporaryDirectory() as directory, endpoint(owner.reply) as (_, origin):
            supervisor, workers = self.adapters(Path(directory).resolve(), origin)
            with self.assertRaisesRegex(FleetError, "MODEL_NO_PROGRESS"):
                await run_fleet(
                    goal="Build",
                    driver=driver,
                    supervisor=supervisor,
                    workers=workers,
                    max_seconds=1,
                    poll_seconds=0.01,
                    record_receipt=lambda _r: None,
                    activity=lambda _n: None,
                )
        self.assertEqual(driver.calls, 1)
        self.assertEqual(owner.originals, [])

    async def test_deadline_cancels_and_awaits_every_pending_provider(self):
        class HangingProvider:
            cancelled = False

            async def run(self, **_arguments):
                try:
                    await asyncio.Event().wait()
                finally:
                    self.cancelled = True

        owner, driver, activity = OwnerFixture(), HangingProvider(), []
        with tempfile.TemporaryDirectory() as directory, endpoint(owner.reply) as (_, origin):
            supervisor, workers = self.adapters(Path(directory).resolve(), origin)
            with self.assertRaisesRegex(FleetError, "RUN_DEADLINE"):
                await run_fleet(
                    goal="Build",
                    driver=driver,
                    supervisor=supervisor,
                    workers=workers,
                    max_seconds=0.08,
                    poll_seconds=0.01,
                    record_receipt=lambda _r: None,
                    activity=activity.append,
                )
        self.assertTrue(driver.cancelled)
        self.assertEqual(activity[-1], 0)
        self.assertEqual(owner.originals, [])

    async def test_replanning_and_failure_states_wake_supervisor_once_with_current_state(self):
        for state in (
            wire.TASK_STATE_NEEDS_REPLAN,
            wire.TASK_STATE_FAILED,
            wire.TASK_STATE_BLOCKED,
        ):
            with self.subTest(state=wire.TaskState.Name(state)):
                owner = OwnerFixture()
                for task in owner.state.tasks:
                    task.state = state
                seen = []

                class RecoveryProvider:
                    async def run(self, *, role, tools, **_arguments):
                        self_role = role
                        tool = next(t for t in tools if t.name == "get_mission_context")
                        result = await tool.handler(
                            ToolCall(
                                "recovery",
                                role,
                                "context",
                                {
                                    "afterTaskName": "",
                                    "expectedMissionSequence": "0",
                                    "maxTasks": 32,
                                },
                            )
                        )
                        seen.append((self_role, [t["state"] for t in result["context"]["tasks"]]))
                        return DriverResult(
                            final_text="Recovery needs an admitted change",
                            receipt={"classification": "TEST_PROVIDER"},
                        )

                with (
                    tempfile.TemporaryDirectory() as directory,
                    endpoint(owner.reply) as (_, origin),
                ):
                    supervisor, workers = self.adapters(Path(directory).resolve(), origin)
                    with self.assertRaisesRegex(FleetError, "MODEL_NO_PROGRESS"):
                        await run_fleet(
                            goal="Build",
                            driver=RecoveryProvider(),
                            supervisor=supervisor,
                            workers=workers,
                            max_seconds=0.2,
                            poll_seconds=0.01,
                            record_receipt=lambda _r: None,
                            activity=lambda _n: None,
                        )
                self.assertEqual(seen, [("supervisor", [wire.TaskState.Name(state)] * 6)])
                self.assertEqual(owner.originals, [])

    async def test_last_context_page_can_prevent_completion(self):
        owner, driver = OwnerFixture(), ProviderFixture()
        for task in owner.state.tasks:
            task.state = wire.TASK_STATE_VERIFIED
        owner.state.tasks[-1].state = wire.TASK_STATE_RUNNING
        pages = []

        def reply(request):
            query = parse_qs(urlsplit(request["path"]).query, keep_blank_values=True)
            pages.append(query["afterTaskName"][0])
            page = context()
            if not query["afterTaskName"][0]:
                page.tasks.extend(owner.state.tasks[:-1])
                page.has_more, page.next_task_name = True, "move-14"
            else:
                self.assertEqual(query["expectedMissionSequence"], ["5"])
                page.tasks.extend(owner.state.tasks[-1:])
            return 200, encoded(page)

        with tempfile.TemporaryDirectory() as directory, endpoint(reply) as (_, origin):
            supervisor, workers = self.adapters(Path(directory).resolve(), origin)
            with self.assertRaisesRegex(FleetError, "RUN_DEADLINE"):
                await run_fleet(
                    goal="Build",
                    driver=driver,
                    supervisor=supervisor,
                    workers=workers,
                    max_seconds=0.08,
                    poll_seconds=0.01,
                    record_receipt=lambda _r: None,
                    activity=lambda _n: None,
                )
        self.assertIn("move-14", pages)
        self.assertEqual(driver.roles, [])

    async def test_changed_pagination_cut_restarts_read_without_restarting_models(self):
        owner, driver = OwnerFixture(), ProviderFixture()
        reads = 0

        def reply(request):
            nonlocal reads
            reads += 1
            if reads == 1:
                page = context()
                page.tasks.extend(owner.state.tasks[:1])
                page.has_more, page.next_task_name = True, "move-10"
                return 200, encoded(page)
            if reads == 2:
                return 409, encoded(
                    wire.Error(code=wire.ERROR_CODE_STALE_REVISION, correlation_id=uid(80))
                )
            page = context()
            page.mission_sequence = 6
            page.tasks.extend(owner.state.tasks)
            for task in page.tasks:
                task.state = wire.TASK_STATE_VERIFIED
            return 200, encoded(page)

        with tempfile.TemporaryDirectory() as directory, endpoint(reply) as (_, origin):
            supervisor, workers = self.adapters(Path(directory).resolve(), origin)
            result = await run_fleet(
                goal="Build",
                driver=driver,
                supervisor=supervisor,
                workers=workers,
                max_seconds=1,
                poll_seconds=0.01,
                record_receipt=lambda _r: None,
                activity=lambda _n: None,
            )
        self.assertTrue(result["operational_tasks_verified"])
        self.assertEqual(result["mission_sequence"], "6")
        self.assertEqual(reads, 3)
        self.assertEqual(driver.roles, [])


if __name__ == "__main__":
    unittest.main()
