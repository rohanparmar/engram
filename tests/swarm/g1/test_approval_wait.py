"""Launcher review lifetime; synthetic lifecycle boundaries, no LIVE calls."""

import asyncio
from contextlib import ExitStack
import tempfile
from pathlib import Path
from types import SimpleNamespace
import unittest
from unittest.mock import AsyncMock, patch

from tools.swarm import launch


class ApprovalWaitTest(unittest.IsolatedAsyncioTestCase):
    async def exercise(self, *, elapsed=7200, stopped=False, cancel=False, stale=False):
        now = 1_800_000_000
        clock = SimpleNamespace(time=lambda: now, monotonic=lambda: float(now))
        host = SimpleNamespace(done=lambda: stopped)
        candidate = {"candidate_sha256": "a" * 64, "cedar_policy_sha256": "b" * 64}
        native = SimpleNamespace(candidate=candidate, host=host)
        native_context = AsyncMock()
        native_context.__aenter__.return_value = native
        backend_context = AsyncMock()
        backend_context.__aenter__.side_effect = RuntimeError("backend reached")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            approval = root / "approval.json"
            config = dict.fromkeys(
                (
                    "workspace",
                    "scene_root",
                    "binary",
                    "database_url",
                    "setup_url",
                    "ui_root",
                    "browser_cli",
                    "codex_binary",
                    "budget_path",
                ),
                str(root),
            )
            config["approval_path"] = str(approval)
            launch.retain(root, "config.json", launch.encoded(config))

            async def review(_seconds):
                nonlocal now
                now += elapsed
                if cancel:
                    raise asyncio.CancelledError
                launch.retain(
                    root,
                    "approval.json",
                    launch.encoded(
                        {
                            **candidate,
                            "operator_approved": True,
                            **({"candidate_sha256": "c" * 64} if stale else {}),
                        }
                    ),
                )

            def prepare(*args):
                native.identity = args[3]
                return native_context

            with ExitStack() as stack:
                stack.enter_context(patch.object(launch, "time", clock))
                stack.enter_context(patch.object(launch, "NativeRun", side_effect=prepare))
                backend = stack.enter_context(
                    patch.object(launch, "BackendRun", return_value=backend_context)
                )
                stack.enter_context(patch.object(launch.asyncio, "sleep", side_effect=review))
                stack.enter_context(patch("builtins.print"))
                try:
                    await launch.launch_config(root / "config.json", live=True)
                finally:
                    native_context.__aexit__.assert_awaited_once()
                    self.backend_calls = backend.call_count
                    self.backend_arguments = backend.call_args
                    self.identity = native.identity

    async def test_review_after_two_hours_reaches_backend_with_exact_approval(self):
        with self.assertRaisesRegex(RuntimeError, "^backend reached$"):
            await self.exercise()
        self.assertEqual(self.backend_calls, 1)
        self.assertEqual(self.backend_arguments.kwargs["approved_policy_sha256"], "b" * 64)
        self.assertEqual(self.identity["not_after"] - self.identity["not_before"], 86400)

    async def test_expired_identity_refuses_before_backend(self):
        with self.assertRaisesRegex(launch.LaunchError, "^OPERATOR_APPROVAL_CANDIDATE_EXPIRED$"):
            await self.exercise(elapsed=86400)
        self.assertEqual(self.backend_calls, 0)

    async def test_stopped_boot_refuses_before_backend(self):
        with self.assertRaisesRegex(launch.LaunchError, "^NATIVE_STOPPED$"):
            await self.exercise(stopped=True)
        self.assertEqual(self.backend_calls, 0)

    async def test_cancellation_cleans_native_without_backend(self):
        with self.assertRaises(asyncio.CancelledError):
            await self.exercise(cancel=True)
        self.assertEqual(self.backend_calls, 0)

    async def test_approval_for_other_candidate_is_not_transferred(self):
        with self.assertRaisesRegex(launch.LaunchError, "OPERATOR_APPROVAL"):
            await self.exercise(elapsed=1, stale=True)
        self.assertEqual(self.backend_calls, 0)


if __name__ == "__main__":
    unittest.main()
