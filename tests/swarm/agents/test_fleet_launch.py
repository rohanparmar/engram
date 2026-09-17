"""Launcher budget/lifecycle with explicit synthetic provider and HTTP fixtures."""

import asyncio
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch
from uuid import UUID
from engram.demo.v1 import swarm_pb2 as wire
from tools.swarm import launch
from tests.swarm.fleet import test_runner as fixture
from tests.swarm.agents.test_mission_tools import endpoint, uid


class FleetLaunchTests(unittest.IsolatedAsyncioTestCase):
    def backend(self, root, origin, activity):
        supervisor, workers = fixture.FleetRunnerTests().adapters(root, origin)
        names = dict(zip(("C1", "C2", "A1", "L1", "I1", "S1"), workers, strict=True))
        initialize = wire.GatewayInitialize(
            execution_profile_version="engram.swarm-demo/execution-profile.v4"
        )
        for robot in workers:
            initialize.skills.add().binding.robot_id = robot
        host = asyncio.get_running_loop().create_future()
        backend = SimpleNamespace(
            ready={"policy_activated": True},
            live=True,
            child=SimpleNamespace(returncode=None),
            native=SimpleNamespace(
                workspace=root,
                host=host,
                initialize=initialize.SerializeToString(),
                identity={
                    "robots": [
                        {"name": name, "robot_id": str(UUID(bytes=robot))}
                        for name, robot in [*names.items(), ("C3", uid(16))]
                    ]
                },
            ),
            mission_tools=lambda role, robot_name=None: (
                supervisor if role == "supervisor" else workers[names[robot_name]]
            ),
            model_activity=activity.append,
        )
        return backend

    async def test_missing_approval_refuses_before_budget_and_provider_start(self):
        with tempfile.TemporaryDirectory() as directory:
            budget = Path(directory) / "budget.json"
            with patch("engram_swarm.agents.codex.CodexDriver.live") as driver:
                with self.assertRaisesRegex(
                    launch.LaunchError, "OPERATOR_POLICY_APPROVAL_REQUIRED"
                ):
                    await launch.run_live_fleet(
                        SimpleNamespace(ready=None),
                        goal="Build",
                        codex_binary=Path("/unused"),
                        budget_path=budget,
                    )
                driver.assert_not_called()
                self.assertFalse(budget.exists())

    async def test_synthetic_provider_run_retains_receipts_and_finishes_budget_after_all_calls(
        self,
    ):
        owner, provider, activity = fixture.OwnerFixture(), fixture.ProviderFixture(), []
        with tempfile.TemporaryDirectory() as directory, endpoint(owner.reply) as (_, origin):
            root = Path(directory).resolve()
            root.chmod(0o700)
            backend = self.backend(root, origin, activity)
            with patch("engram_swarm.agents.codex.CodexDriver.live", return_value=provider):
                result = await launch.run_live_fleet(
                    backend,
                    goal="Build",
                    codex_binary=Path("/unused"),
                    budget_path=root / "budget.json",
                )
            self.assertTrue(result["operational_tasks_verified"])
            self.assertEqual(result["final_goal_acceptance"], "NOT_EVALUATED")
            self.assertEqual(provider.active, 0)
            self.assertEqual(activity[-1], 0)
            self.assertEqual(len(list(root.glob("fleet-model-*.json"))), 7)
            self.assertGreater(result["live_seconds"], 0)
            state = json.loads((root / "budget.json").read_bytes())
            self.assertGreater(state["charged_ns"], 0)
            self.assertLess(state["charged_ns"], 300_000_000_000)

    async def test_native_failure_cancels_and_awaits_provider_before_budget_finalization(self):
        started, cancelled = asyncio.Event(), asyncio.Event()

        class PendingProvider:
            async def run(self, **_arguments):
                started.set()
                try:
                    await asyncio.Event().wait()
                finally:
                    cancelled.set()

        owner, activity = fixture.OwnerFixture(), []
        with tempfile.TemporaryDirectory() as directory, endpoint(owner.reply) as (_, origin):
            root = Path(directory).resolve()
            root.chmod(0o700)
            backend = self.backend(root, origin, activity)
            with patch(
                "engram_swarm.agents.codex.CodexDriver.live", return_value=PendingProvider()
            ):
                running = asyncio.create_task(
                    launch.run_live_fleet(
                        backend,
                        goal="Build",
                        codex_binary=Path("/unused"),
                        budget_path=root / "budget.json",
                    )
                )
                await asyncio.wait_for(started.wait(), timeout=1)
                backend.native.host.set_result(None)
                with self.assertRaisesRegex(launch.LaunchError, "RUNTIME_STOPPED"):
                    await asyncio.wait_for(running, timeout=1)
            self.assertTrue(cancelled.is_set())
            self.assertEqual(activity[-1], 0)
            state = json.loads((root / "budget.json").read_bytes())
            self.assertTrue(0 < state["charged_ns"] < 300_000_000_000)
            self.assertEqual(list(root.glob("fleet-result-*.json")), [])


if __name__ == "__main__":
    unittest.main()
