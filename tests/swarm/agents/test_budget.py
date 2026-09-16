"""Operator wall-clock authority survives process loss and concurrent startup."""

from __future__ import annotations

import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "python"))
from engram_swarm.agents.budget import BudgetError, LiveBudget, OperatorLimits  # noqa: E402


class BudgetTests(unittest.TestCase):
    def test_authorized_limits_do_not_enable_api_or_reset_live_time(self):
        limits = OperatorLimits.load(ROOT / "config/swarm/operator-limits.json")
        self.assertEqual(limits.total_live_seconds, 1800)
        self.assertEqual(limits.driver, "codex-app-server")
        self.assertEqual(limits.model, "gpt-6-astra")
        self.assertEqual(limits.future_api_spend_cap_usd, "100.00")
        self.assertIsNone(limits.future_api_key_source)

    def test_clean_window_charges_actual_time_and_reopens_without_reset(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "budget.json"
            with LiveBudget.reserve(path, total_seconds=2, window_seconds=1) as window:
                time.sleep(0.02)
                charged = window.finish()
                self.assertGreaterEqual(charged, 0.02)
                self.assertLess(charged, 1)
            with LiveBudget.reserve(path, total_seconds=2, window_seconds=0.5) as next_window:
                self.assertLessEqual(next_window.unreserved_seconds, 1.48)
                self.assertGreater(next_window.unreserved_seconds, 0.5)
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)

    def test_crashed_process_keeps_full_reservation_charged(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "budget.json"
            code = (
                "import os; from pathlib import Path; "
                "from engram_swarm.agents.budget import LiveBudget; "
                "window=LiveBudget.reserve(Path(os.environ['SWARM_TEST_BUDGET']), "
                "total_seconds=1, window_seconds=0.75); os._exit(23)"
            )
            result = subprocess.run(
                [sys.executable, "-c", code],
                env={
                    **os.environ,
                    "PYTHONPATH": str(ROOT / "python"),
                    "SWARM_TEST_BUDGET": str(path),
                },
                capture_output=True,
                check=False,
                timeout=10,
            )
            self.assertEqual(result.returncode, 23, result.stderr)
            with self.assertRaisesRegex(BudgetError, "BUDGET_EXHAUSTED"):
                LiveBudget.reserve(path, total_seconds=1, window_seconds=0.3)
            with LiveBudget.reserve(path, total_seconds=1, window_seconds=0.2):
                pass

    def test_process_loss_during_refund_cannot_undercharge_elapsed_time(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "budget.json"
            code = """
from pathlib import Path
import os
import time
from engram_swarm.agents.budget import LiveBudget
window = LiveBudget.reserve(Path(os.environ['SWARM_TEST_BUDGET']),
                            total_seconds=10, window_seconds=2)
time.sleep(1.9)
original_write = os.write
def interrupted(descriptor, data):
    # A real short write stops after the first replacement charge digit.
    original_write(descriptor, data[:data.index(b': ') + 3])
    os.fsync(descriptor)
    os._exit(23)
os.write = interrupted
window.finish()
"""
            result = subprocess.run(
                [sys.executable, "-c", code],
                env={
                    **os.environ,
                    "PYTHONPATH": str(ROOT / "python"),
                    "SWARM_TEST_BUDGET": str(path),
                },
                capture_output=True,
                check=False,
                timeout=10,
            )
            self.assertEqual(result.returncode, 23, result.stderr)
            with self.assertRaises(BudgetError):
                LiveBudget.reserve(path, total_seconds=10, window_seconds=8.5)

    def test_concurrent_process_cannot_reserve_the_same_campaign_window(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "budget.json"
            with LiveBudget.reserve(path, total_seconds=1, window_seconds=0.5):
                result = subprocess.run(
                    [
                        sys.executable,
                        "-c",
                        "import os; from pathlib import Path; "
                        "from engram_swarm.agents.budget import LiveBudget; "
                        "LiveBudget.reserve(Path(os.environ['SWARM_TEST_BUDGET']), "
                        "total_seconds=1, window_seconds=0.25)",
                    ],
                    env={
                        **os.environ,
                        "PYTHONPATH": str(ROOT / "python"),
                        "SWARM_TEST_BUDGET": str(path),
                    },
                    capture_output=True,
                    check=False,
                    timeout=10,
                )
                self.assertNotEqual(result.returncode, 0)
                self.assertIn(b"BUDGET_IN_USE", result.stderr)

    def test_deadline_cannot_be_extended_or_overrun_refunded(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "budget.json"
            with LiveBudget.reserve(path, total_seconds=0.03, window_seconds=0.03) as window:
                time.sleep(0.04)
                with self.assertRaisesRegex(BudgetError, "BUDGET_EXHAUSTED"):
                    window.require_time()
                with self.assertRaisesRegex(BudgetError, "DEADLINE_OVERRUN"):
                    window.finish()
            with self.assertRaisesRegex(BudgetError, "LIMIT_CHANGED"):
                LiveBudget.reserve(path, total_seconds=2, window_seconds=1)
            with self.assertRaisesRegex(BudgetError, "BUDGET_EXHAUSTED"):
                LiveBudget.reserve(path, total_seconds=0.03, window_seconds=0.01)

    def test_corrupt_retained_state_and_symlink_do_not_start_a_new_budget(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "budget.json"
            path.write_text('{"partial":')
            with self.assertRaisesRegex(BudgetError, "INVALID_BUDGET_STATE"):
                LiveBudget.reserve(path, total_seconds=1, window_seconds=0.5)
            link = Path(directory) / "link.json"
            link.symlink_to(path)
            with self.assertRaisesRegex(BudgetError, "INVALID_BUDGET_FILE"):
                LiveBudget.reserve(link, total_seconds=1, window_seconds=0.5)


if __name__ == "__main__":
    unittest.main()
