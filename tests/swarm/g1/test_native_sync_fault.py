"""Installed arm64 fcntl injection preflight; no native world or DB fault."""

from __future__ import annotations

import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[3]


@unittest.skipUnless(
    platform.system() == "Darwin" and platform.machine() == "arm64", "arm64 macOS only"
)
class NativeSyncFaultTests(unittest.TestCase):
    def setUp(self):
        parent = ROOT / ".cache/gw"
        parent.mkdir(parents=True, exist_ok=True)
        temporary = tempfile.TemporaryDirectory(prefix="sync-", dir=parent)
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()
        self.environment = {
            name: os.environ[name] for name in ("PATH", "LANG", "TMPDIR") if name in os.environ
        }
        self.shim = self.root / "fault.dylib"
        self.program = self.root / "preflight"
        for name, output, options in (
            ("native_sync_fault.c", self.shim, ["-dynamiclib"]),
            ("native_sync_fault_preflight.c", self.program, []),
        ):
            self.run_command(
                "build-" + name,
                [
                    "xcrun",
                    "clang",
                    "-arch",
                    "arm64",
                    "-O1",
                    "-Wall",
                    "-Wextra",
                    "-Werror",
                    *options,
                    str(Path(__file__).with_name(name)),
                    "-o",
                    str(output),
                ],
            )

    def retain(self, name, raw):
        if evidence := os.environ.get("ENGRAM_SYNC_FAULT_EVIDENCE_DIR"):
            target = Path(evidence) / self._testMethodName / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(raw)

    def run_command(self, name, command, updates=None):
        process = subprocess.run(
            command, env=self.environment | (updates or {}), capture_output=True, timeout=15
        )
        self.retain(name + ".stdout", process.stdout)
        self.retain(name + ".stderr", process.stderr)
        self.retain(
            name + ".json",
            (
                json.dumps(
                    {
                        "command": command,
                        "environment_updates": updates or {},
                        "exit_code": process.returncode,
                    }
                )
                + "\n"
            ).encode(),
        )
        self.assertEqual(process.returncode, 0, process.stdout + process.stderr)
        return process

    def test_forwarding_and_one_shot_directory_fault(self):
        directory = self.root / "delivery"
        directory.mkdir(mode=0o700)
        marker = self.root / "arm"
        result = self.run_command(
            "armed",
            [str(self.program), str(directory), str(marker), "armed"],
            {
                "DYLD_INSERT_LIBRARIES": str(self.shim),
                "ENGRAM_SWARM_SYNC_FAULT_MARKER": str(marker),
            },
        )
        self.assertEqual(json.loads(result.stdout)["first_errno"], 5)
        self.assertFalse(marker.exists())
        receipt = marker.with_suffix(".fired").read_bytes()
        self.retain("arm.fired", receipt)
        self.assertEqual(
            json.loads(receipt)["report_name"], "01940000-0000-7000-8000-000000000001-1.pb"
        )

    def test_cargo_runner_sets_dyld_only_at_native_exec(self):
        directory = self.root / "delivery"
        directory.mkdir(mode=0o700)
        marker = self.root / "arm"
        result = self.run_command(
            "runner",
            [
                sys.executable,
                str(Path(__file__).with_name("native_sync_fault_runner.py")),
                str(self.program),
                str(directory),
                str(marker),
                "armed",
            ],
            {
                "ENGRAM_SWARM_SYNC_FAULT_LIBRARY": str(self.shim),
                "ENGRAM_SWARM_SYNC_FAULT_MARKER": str(marker),
            },
        )
        self.assertEqual(json.loads(result.stdout)["first_errno"], 5)
        self.assertFalse(marker.exists())
        self.retain("arm.fired", marker.with_suffix(".fired").read_bytes())

    def test_unrelated_and_unarmed_syncs_forward(self):
        for mode in (
            "wrong-pid",
            "wrong-device",
            "wrong-inode",
            "missing-report",
            "nonprivate-marker",
            "no-marker",
        ):
            with self.subTest(mode=mode):
                directory = self.root / mode
                directory.mkdir(mode=0o700)
                marker = self.root / (mode + ".arm")
                result = self.run_command(
                    mode,
                    [str(self.program), str(directory), str(marker), mode],
                    {
                        "DYLD_INSERT_LIBRARIES": str(self.shim),
                        "ENGRAM_SWARM_SYNC_FAULT_MARKER": str(marker),
                    },
                )
                self.assertEqual(json.loads(result.stdout)["first_result"], 0)
                self.assertEqual(marker.exists(), mode != "no-marker")
                self.assertFalse(Path(str(marker) + ".fired").exists())


if __name__ == "__main__":
    unittest.main()
