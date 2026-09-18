#!/usr/bin/env python3
"""Prove the acceptance negatives fail through the real underlying tools."""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
from pathlib import Path
import re
import shlex
import shutil
import subprocess
import tempfile
import unittest
from unittest import mock


ROOT = Path(__file__).resolve().parents[1]
FORMAT_SPEC = importlib.util.spec_from_file_location("ci_format", ROOT / "scripts/ci_format.py")
assert FORMAT_SPEC is not None and FORMAT_SPEC.loader is not None
CI_FORMAT = importlib.util.module_from_spec(FORMAT_SPEC)
FORMAT_SPEC.loader.exec_module(CI_FORMAT)


class CiAcceptanceSelfTest(unittest.TestCase):
    def test_campaign_reconciliation_covers_each_original_requirement(self) -> None:
        campaign = ROOT / "docs/campaigns/persistent-memory"
        records = [
            json.loads(line)
            for line in (campaign / "sources/DEMO_TASKS.jsonl").read_text().splitlines()
        ]
        report = (campaign / "RECONCILIATION.md").read_text()
        expected = []
        for task in records[1:]:
            for kind, field in (("I", "implementation_changes"), ("A", "acceptance")):
                for index, requirement in enumerate(task[field], 1):
                    row = f"{task['id']}.{kind}{index}"
                    expected.append(row)
                    self.assertIn(f"| {row} | {requirement.replace('|', '&#124;')} |", report)
        actual = re.findall(r"^\| ([CEHX]-\d{2}\.[IA]\d+) \|", report, re.MULTILINE)
        self.assertCountEqual(actual, expected)

    def test_recovered_originals_are_verified_not_reformatted(self) -> None:
        source = "docs/campaigns/persistent-memory/sources/"
        paths = {
            source + "validate_demo_bundle.py",
            source + "TASK_SCHEMA.json",
            source + "unlisted.py",
            "scripts/ci_format.py",
        }
        python_paths, prettier_paths, _ = CI_FORMAT.formatter_inputs(paths, paths)
        self.assertEqual(python_paths, [source + "unlisted.py", "scripts/ci_format.py"])
        self.assertEqual(prettier_paths, [])

    def test_recovered_source_tampering_cannot_bypass_format_gate(self) -> None:
        prefix = Path("docs/campaigns/persistent-memory/sources")
        with tempfile.TemporaryDirectory() as temporary:
            repository = Path(temporary)
            directory = repository / prefix
            shutil.copytree(ROOT / prefix, directory)
            swarm = Path("docs/campaigns/swarm-demo")
            shutil.copytree(ROOT / swarm / "source-v1", repository / swarm / "source-v1")
            shutil.copyfile(
                ROOT / swarm / "source-v1-import.json", repository / swarm / "source-v1-import.json"
            )
            original = directory / "validate_demo_bundle.py"
            manifest = directory / "MANIFEST.json"
            original_wire = original.read_bytes()
            manifest_wire = manifest.read_bytes()
            with mock.patch.object(CI_FORMAT, "ROOT", repository):
                for name in ("validate_demo_bundle.py", "MANIFEST.json"):
                    with self.subTest(tampered=name):
                        path = directory / name
                        retained = path.read_bytes()
                        path.write_bytes(retained + b"\n")
                        with self.assertRaisesRegex(RuntimeError, "mismatch"):
                            CI_FORMAT.formatter_inputs(set(), set())
                        path.write_bytes(retained)
                original.unlink()
                with self.assertRaises(FileNotFoundError):
                    CI_FORMAT.formatter_inputs(set(), set())
                outside = repository / "outside.py"
                outside.write_bytes(original_wire)
                original.symlink_to(outside)
                with self.assertRaisesRegex(RuntimeError, "symlink"):
                    CI_FORMAT.formatter_inputs(set(), set())
                original.unlink()
                original.write_bytes(original_wire)
                self.assertEqual(manifest.read_bytes(), manifest_wire)
                self.assertEqual(len(CI_FORMAT.immutable_source_paths()), 50)

    def test_whole_repository_sources_are_formatter_inputs(self) -> None:
        all_paths = CI_FORMAT.visible_paths()
        python_paths, prettier_paths, cpp_paths = CI_FORMAT.formatter_inputs(all_paths, set())
        self.assertIn("scripts/check_docs_links.py", python_paths)
        self.assertIn("tests/conformance/typescript/src/runner.ts", prettier_paths)
        self.assertIn("tests/conformance/cpp/runner.cpp", cpp_paths)

    def test_prettier_exclusions_are_exact_and_preserve_changed_yaml(self) -> None:
        expected_exclusions = {
            "Engram_Agent_Task_Graph_v1.0.yaml",
            "pnpm-lock.yaml",
            "tests/conformance/cpp/dependencies.lock.json",
            "demo/swarm/assets/authored-worksite-v1/scene-package.json",
            "demo/swarm/assets/authored-worksite-v1/light-probes.json",
            "demo/swarm/assets/authored-worksite-v1/navigation.json",
            "demo/swarm/assets/construction-worksite-v1/scene-package.json",
            "demo/swarm/assets/construction-worksite-v1/native-visuals.json",
            "demo/swarm/assets/construction-worksite-v1/light-probes.json",
            "demo/swarm/assets/construction-worksite-v1/navigation.json",
            "demo/swarm/assets/construction-full-worksite-v3/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v3/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v3/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v3/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v3/navigation.json",
            "demo/swarm/assets/construction-full-worksite-v4/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v4/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v4/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v4/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v4/navigation.json",
            "demo/swarm/assets/construction-full-worksite-v5/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v5/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v5/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v5/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v5/navigation.json",
            "demo/swarm/assets/construction-full-worksite-v6/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v6/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v6/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v6/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v6/navigation.json",
            "demo/swarm/physics/construction-full-v6/battery.json",
            "demo/swarm/physics/construction-full-v6/charging.json",
            "demo/swarm/physics/construction-full-v6/energy.json",
            "demo/swarm/physics/construction-full-v6/manifest.json",
            "demo/swarm/physics/construction-full-v6/profile.json",
            "demo/swarm/physics/construction-full-v6/routes.json",
            "demo/swarm/physics/construction-full-v6/stock.json",
            "demo/swarm/assets/construction-full-worksite-v7/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v7/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v7/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v7/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v7/navigation.json",
            "demo/swarm/physics/construction-full-v7/battery.json",
            "demo/swarm/physics/construction-full-v7/charging.json",
            "demo/swarm/physics/construction-full-v7/energy.json",
            "demo/swarm/physics/construction-full-v7/manifest.json",
            "demo/swarm/physics/construction-full-v7/profile.json",
            "demo/swarm/physics/construction-full-v7/routes.json",
            "demo/swarm/physics/construction-full-v7/stock.json",
            "demo/swarm/assets/construction-full-worksite-v8/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v8/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v8/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v8/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v8/navigation.json",
            "demo/swarm/physics/construction-full-v8/battery.json",
            "demo/swarm/physics/construction-full-v8/charging.json",
            "demo/swarm/physics/construction-full-v8/energy.json",
            "demo/swarm/physics/construction-full-v8/manifest.json",
            "demo/swarm/physics/construction-full-v8/profile.json",
            "demo/swarm/physics/construction-full-v8/routes.json",
            "demo/swarm/physics/construction-full-v8/stock.json",
            "demo/swarm/assets/construction-full-worksite-v9/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v9/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v9/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v9/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v9/navigation.json",
            "demo/swarm/physics/construction-full-v9/battery.json",
            "demo/swarm/physics/construction-full-v9/charging.json",
            "demo/swarm/physics/construction-full-v9/energy.json",
            "demo/swarm/physics/construction-full-v9/manifest.json",
            "demo/swarm/physics/construction-full-v9/profile.json",
            "demo/swarm/physics/construction-full-v9/routes.json",
            "demo/swarm/physics/construction-full-v9/stock.json",
            "demo/swarm/assets/construction-full-worksite-v10/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v10/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v10/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v10/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v10/navigation.json",
            "demo/swarm/physics/construction-full-v10/battery.json",
            "demo/swarm/physics/construction-full-v10/charging.json",
            "demo/swarm/physics/construction-full-v10/energy.json",
            "demo/swarm/physics/construction-full-v10/manifest.json",
            "demo/swarm/physics/construction-full-v10/profile.json",
            "demo/swarm/physics/construction-full-v10/routes.json",
            "demo/swarm/physics/construction-full-v10/stock.json",
            "demo/swarm/assets/construction-full-worksite-v11/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v11/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v11/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v11/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v11/navigation.json",
            "demo/swarm/physics/construction-full-v11/battery.json",
            "demo/swarm/physics/construction-full-v11/charging.json",
            "demo/swarm/physics/construction-full-v11/energy.json",
            "demo/swarm/physics/construction-full-v11/manifest.json",
            "demo/swarm/physics/construction-full-v11/profile.json",
            "demo/swarm/physics/construction-full-v11/routes.json",
            "demo/swarm/physics/construction-full-v11/stock.json",
            "demo/swarm/assets/construction-full-worksite-v12/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v12/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v12/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v12/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v12/navigation.json",
            "demo/swarm/physics/construction-full-v12/battery.json",
            "demo/swarm/physics/construction-full-v12/charging.json",
            "demo/swarm/physics/construction-full-v12/energy.json",
            "demo/swarm/physics/construction-full-v12/manifest.json",
            "demo/swarm/physics/construction-full-v12/profile.json",
            "demo/swarm/physics/construction-full-v12/routes.json",
            "demo/swarm/physics/construction-full-v12/stock.json",
            "demo/swarm/assets/construction-full-worksite-v13/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v13/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v13/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v13/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v13/navigation.json",
            "demo/swarm/physics/construction-full-v13/battery.json",
            "demo/swarm/physics/construction-full-v13/charging.json",
            "demo/swarm/physics/construction-full-v13/energy.json",
            "demo/swarm/physics/construction-full-v13/manifest.json",
            "demo/swarm/physics/construction-full-v13/profile.json",
            "demo/swarm/physics/construction-full-v13/routes.json",
            "demo/swarm/physics/construction-full-v13/stock.json",
            "demo/swarm/assets/construction-full-worksite-v15/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v15/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v15/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v15/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v15/navigation.json",
            "demo/swarm/physics/construction-full-v15/battery.json",
            "demo/swarm/physics/construction-full-v15/charging.json",
            "demo/swarm/physics/construction-full-v15/energy.json",
            "demo/swarm/physics/construction-full-v15/manifest.json",
            "demo/swarm/physics/construction-full-v15/profile.json",
            "demo/swarm/physics/construction-full-v15/routes.json",
            "demo/swarm/physics/construction-full-v15/stock.json",
            "demo/swarm/assets/construction-carrier-worksite-v2/light-probes.json",
            "demo/swarm/assets/construction-carrier-worksite-v2/native-fixed-visuals.json",
            "demo/swarm/assets/construction-carrier-worksite-v2/native-visuals.json",
            "demo/swarm/assets/construction-carrier-worksite-v2/navigation.json",
            "demo/swarm/assets/construction-carrier-worksite-v2/scene-package.json",
            "demo/swarm/assets/construction-carrier-worksite-v3/light-probes.json",
            "demo/swarm/assets/construction-carrier-worksite-v3/native-fixed-visuals.json",
            "demo/swarm/assets/construction-carrier-worksite-v3/native-visuals.json",
            "demo/swarm/assets/construction-carrier-worksite-v3/navigation.json",
            "demo/swarm/assets/construction-carrier-worksite-v3/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v14/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v14/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v14/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v14/navigation.json",
            "demo/swarm/assets/construction-full-worksite-v14/scene-package.json",
            "demo/swarm/physics/construction-carrier-v2/battery.json",
            "demo/swarm/physics/construction-carrier-v2/carrier.json",
            "demo/swarm/physics/construction-carrier-v2/charging.json",
            "demo/swarm/physics/construction-carrier-v2/energy.json",
            "demo/swarm/physics/construction-carrier-v2/floor-targets.json",
            "demo/swarm/physics/construction-carrier-v2/manifest.json",
            "demo/swarm/physics/construction-carrier-v2/profile.json",
            "demo/swarm/physics/construction-carrier-v2/stock.json",
            "demo/swarm/physics/construction-carrier-v3/battery.json",
            "demo/swarm/physics/construction-carrier-v3/carrier.json",
            "demo/swarm/physics/construction-carrier-v3/charging.json",
            "demo/swarm/physics/construction-carrier-v3/energy.json",
            "demo/swarm/physics/construction-carrier-v3/floor-targets.json",
            "demo/swarm/physics/construction-carrier-v3/manifest.json",
            "demo/swarm/physics/construction-carrier-v3/pickup-trajectory.json",
            "demo/swarm/physics/construction-carrier-v3/profile.json",
            "demo/swarm/physics/construction-carrier-v3/stock.json",
            "demo/swarm/physics/construction-full-v14/battery.json",
            "demo/swarm/physics/construction-full-v14/charging.json",
            "demo/swarm/physics/construction-full-v14/energy.json",
            "demo/swarm/physics/construction-full-v14/manifest.json",
            "demo/swarm/physics/construction-full-v14/profile.json",
            "demo/swarm/physics/construction-full-v14/routes.json",
            "demo/swarm/physics/construction-full-v14/stock.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v1/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v2/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v3/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v4/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v1/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v2/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v3/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v4/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v1/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v2/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v3/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v4/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v1/navigation.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v2/navigation.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v3/navigation.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v4/navigation.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v1/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v2/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v3/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-carrier-v4/scene-package.json",
            "demo/swarm/physics/construction-full-carrier-v1/battery.json",
            "demo/swarm/physics/construction-full-carrier-v2/battery.json",
            "demo/swarm/physics/construction-full-carrier-v3/battery.json",
            "demo/swarm/physics/construction-full-carrier-v4/battery.json",
            "demo/swarm/physics/construction-full-carrier-v1/carrier.json",
            "demo/swarm/physics/construction-full-carrier-v2/carrier.json",
            "demo/swarm/physics/construction-full-carrier-v3/carrier.json",
            "demo/swarm/physics/construction-full-carrier-v4/carrier.json",
            "demo/swarm/physics/construction-full-carrier-v1/charging.json",
            "demo/swarm/physics/construction-full-carrier-v2/charging.json",
            "demo/swarm/physics/construction-full-carrier-v3/charging.json",
            "demo/swarm/physics/construction-full-carrier-v4/charging.json",
            "demo/swarm/physics/construction-full-carrier-v1/energy.json",
            "demo/swarm/physics/construction-full-carrier-v2/energy.json",
            "demo/swarm/physics/construction-full-carrier-v3/energy.json",
            "demo/swarm/physics/construction-full-carrier-v4/energy.json",
            "demo/swarm/physics/construction-full-carrier-v1/floor-targets.json",
            "demo/swarm/physics/construction-full-carrier-v2/floor-targets.json",
            "demo/swarm/physics/construction-full-carrier-v3/floor-targets.json",
            "demo/swarm/physics/construction-full-carrier-v4/floor-targets.json",
            "demo/swarm/physics/construction-full-carrier-v1/manifest.json",
            "demo/swarm/physics/construction-full-carrier-v2/manifest.json",
            "demo/swarm/physics/construction-full-carrier-v3/manifest.json",
            "demo/swarm/physics/construction-full-carrier-v4/manifest.json",
            "demo/swarm/physics/construction-full-carrier-v1/profile.json",
            "demo/swarm/physics/construction-full-carrier-v2/profile.json",
            "demo/swarm/physics/construction-full-carrier-v3/profile.json",
            "demo/swarm/physics/construction-full-carrier-v4/profile.json",
            "demo/swarm/physics/construction-full-carrier-v1/routes.json",
            "demo/swarm/physics/construction-full-carrier-v2/routes.json",
            "demo/swarm/physics/construction-full-carrier-v3/routes.json",
            "demo/swarm/physics/construction-full-carrier-v4/routes.json",
            "demo/swarm/physics/construction-full-carrier-v1/stock.json",
            "demo/swarm/physics/construction-full-carrier-v2/stock.json",
            "demo/swarm/physics/construction-full-carrier-v3/stock.json",
            "demo/swarm/physics/construction-full-carrier-v4/stock.json",
            "demo/swarm/assets/construction-full-worksite-v16/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v16/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v16/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v16/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v16/navigation.json",
            "demo/swarm/physics/construction-full-v16/battery.json",
            "demo/swarm/physics/construction-full-v16/charging.json",
            "demo/swarm/physics/construction-full-v16/energy.json",
            "demo/swarm/physics/construction-full-v16/manifest.json",
            "demo/swarm/physics/construction-full-v16/profile.json",
            "demo/swarm/physics/construction-full-v16/routes.json",
            "demo/swarm/physics/construction-full-v16/stock.json",
            "demo/swarm/assets/construction-full-worksite-v17/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v18/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v19/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v20/scene-package.json",
            "demo/swarm/assets/construction-full-worksite-v17/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v18/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v19/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v20/native-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v17/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v18/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v19/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v20/native-fixed-visuals.json",
            "demo/swarm/assets/construction-full-worksite-v17/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v18/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v19/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v20/light-probes.json",
            "demo/swarm/assets/construction-full-worksite-v17/navigation.json",
            "demo/swarm/assets/construction-full-worksite-v18/navigation.json",
            "demo/swarm/assets/construction-full-worksite-v19/navigation.json",
            "demo/swarm/assets/construction-full-worksite-v20/navigation.json",
            "demo/swarm/physics/construction-full-v17/battery.json",
            "demo/swarm/physics/construction-full-v18/battery.json",
            "demo/swarm/physics/construction-full-v19/battery.json",
            "demo/swarm/physics/construction-full-v20/battery.json",
            "demo/swarm/physics/construction-full-v17/charging.json",
            "demo/swarm/physics/construction-full-v18/charging.json",
            "demo/swarm/physics/construction-full-v19/charging.json",
            "demo/swarm/physics/construction-full-v20/charging.json",
            "demo/swarm/physics/construction-full-v17/energy.json",
            "demo/swarm/physics/construction-full-v18/energy.json",
            "demo/swarm/physics/construction-full-v19/energy.json",
            "demo/swarm/physics/construction-full-v20/energy.json",
            "demo/swarm/physics/construction-full-v17/manifest.json",
            "demo/swarm/physics/construction-full-v18/manifest.json",
            "demo/swarm/physics/construction-full-v19/manifest.json",
            "demo/swarm/physics/construction-full-v20/manifest.json",
            "demo/swarm/physics/construction-full-v17/profile.json",
            "demo/swarm/physics/construction-full-v18/profile.json",
            "demo/swarm/physics/construction-full-v19/profile.json",
            "demo/swarm/physics/construction-full-v20/profile.json",
            "demo/swarm/physics/construction-full-v17/routes.json",
            "demo/swarm/physics/construction-full-v18/routes.json",
            "demo/swarm/physics/construction-full-v19/routes.json",
            "demo/swarm/physics/construction-full-v20/routes.json",
            "demo/swarm/physics/construction-full-v17/stock.json",
            "demo/swarm/physics/construction-full-v18/stock.json",
            "demo/swarm/physics/construction-full-v19/stock.json",
            "demo/swarm/physics/construction-full-v20/stock.json",
            "demo/swarm/physics/construction-v1/profile.json",
            "demo/swarm/physics/construction-v1/stock.json",
            "demo/swarm/physics/g1-profile.json",
            "demo/swarm/physics/qualification-evidence.json",
            "demo/swarm/robots/g1-visuals.json",
        }
        self.assertEqual(CI_FORMAT.PRETTIER_EXCLUDED_PATHS, expected_exclusions)
        ordinary_paths = {
            "config/ordinary.yaml",
            "demo/swarm/assets/authored-worksite-v1/ordinary.json",
            "demo/swarm/assets/construction-full-worksite-v5/ordinary.json",
            "demo/swarm/physics/ordinary.json",
            "demo/swarm/robots/ordinary.json",
        }
        all_paths = expected_exclusions | ordinary_paths
        _, prettier_paths, _ = CI_FORMAT.formatter_inputs(all_paths, all_paths)
        self.assertEqual(prettier_paths, sorted(ordinary_paths))

        with tempfile.TemporaryDirectory() as temporary:
            repository = Path(temporary)
            subprocess.run(["git", "init", "-q", "-b", "main"], cwd=repository, check=True)
            subprocess.run(
                ["git", "config", "user.email", "ci-fixture@example.invalid"],
                cwd=repository,
                check=True,
            )
            subprocess.run(
                ["git", "config", "user.name", "CI fixture"],
                cwd=repository,
                check=True,
            )
            graph = repository / "Engram_Agent_Task_Graph_v1.0.yaml"
            graph.write_text("tasks:\n- status: TODO\n", encoding="utf-8")
            subprocess.run(["git", "add", graph.name], cwd=repository, check=True)
            subprocess.run(["git", "commit", "-qm", "base"], cwd=repository, check=True)
            base = subprocess.run(
                ["git", "rev-parse", "HEAD"],
                cwd=repository,
                check=True,
                capture_output=True,
                text=True,
            ).stdout.strip()
            graph.write_text("tasks:\n- status: DONE  \n", encoding="utf-8")
            subprocess.run(["git", "commit", "-qam", "candidate"], cwd=repository, check=True)
            self.assertEqual(
                subprocess.run(
                    ["git", "status", "--porcelain"],
                    cwd=repository,
                    check=True,
                    capture_output=True,
                    text=True,
                ).stdout,
                "",
            )
            candidate_tree = subprocess.run(
                ["git", "rev-parse", "HEAD^{tree}"],
                cwd=repository,
                check=True,
                capture_output=True,
                text=True,
            ).stdout.strip()
            unrelated = subprocess.run(
                ["git", "commit-tree", candidate_tree, "-m", "unrelated"],
                cwd=repository,
                check=True,
                capture_output=True,
                text=True,
            ).stdout.strip()

            with mock.patch.object(CI_FORMAT, "ROOT", repository):
                with mock.patch.dict(os.environ, {"ENGRAM_CI_BASE_REF": "main"}):
                    with self.assertRaisesRegex(RuntimeError, "full 40-hex"):
                        CI_FORMAT.comparison_base()
                with mock.patch.dict(os.environ, {"ENGRAM_CI_BASE_REF": unrelated}):
                    with self.assertRaisesRegex(RuntimeError, "not an ancestor"):
                        CI_FORMAT.comparison_base()
                with mock.patch.dict(os.environ, {"ENGRAM_CI_BASE_REF": base}):
                    resolved = CI_FORMAT.comparison_base()
                    self.assertEqual(resolved, base)
                    with self.assertRaises(subprocess.CalledProcessError):
                        CI_FORMAT.check_whitespace(resolved)

    def test_direct_prettier_traversal_preserves_generated_and_legacy_bytes(self) -> None:
        # Execute format.sh's traversal arguments with the installed formatter,
        # without package-manager setup or unrelated language gates.
        command = next(
            shlex.split(line)
            for line in (ROOT / "scripts/format.sh").read_text().splitlines()
            if line.strip().startswith("pnpm exec prettier ")
        )
        original = b"const x={a:1};\n"
        preserved_paths = {
            "ui/swarm/dist/generated.js": original,
            "sdk/typescript/native-source/tests/fixtures/measurement-response.json": b'{"a":1}\n',
        }
        ordinary_paths = ("ui/swarm/src/ordinary.ts", "sdk/ordinary.ts")
        with tempfile.TemporaryDirectory() as temporary:
            repository = Path(temporary)
            shutil.copyfile(ROOT / ".prettierignore", repository / ".prettierignore")
            for name, wire in (preserved_paths | dict.fromkeys(ordinary_paths, original)).items():
                path = repository / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(wire)
            completed = subprocess.run(
                ["node", str(ROOT / "node_modules/prettier/bin/prettier.cjs"), *command[3:]],
                cwd=repository,
                capture_output=True,
                text=True,
                timeout=30,
                check=False,
            )
            self.assertEqual(completed.returncode, 0, completed.stdout + completed.stderr)
            for name, wire in preserved_paths.items():
                self.assertEqual((repository / name).read_bytes(), wire, name)
            for name in ordinary_paths:
                self.assertEqual((repository / name).read_bytes(), b"const x = { a: 1 };\n", name)

    def test_broken_format_is_rejected_by_rustfmt(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Path(temporary) / "broken.rs"
            shutil.copy2(ROOT / "tests/fixtures/ci/broken_format.rs.txt", fixture)
            completed = subprocess.run(
                ["rustfmt", "--check", str(fixture)],
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("deliberately_broken_format", completed.stdout + completed.stderr)

    def test_broken_proto_is_rejected_by_buf_lint(self) -> None:
        completed = subprocess.run(
            ["buf", "lint", "tests/fixtures/proto/lint"],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(completed.returncode, 0)
        diagnostic = completed.stdout + completed.stderr
        self.assertIn('Field name "BadField"', diagnostic)
        self.assertIn("lower_snake_case", diagnostic)

    def test_disallowed_license_reaches_policy_gate(self) -> None:
        completed = subprocess.run(
            [
                "python3",
                "scripts/check_dependency_licenses.py",
                "--inventory-file",
                "tests/fixtures/ci/disallowed-license.json",
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("denied license token GPL-3.0-only", completed.stderr)

    def test_broken_unit_test_reaches_unittest_runner(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Path(temporary) / "test_broken.py"
            shutil.copy2(ROOT / "tests/fixtures/ci/broken_test.py.txt", fixture)
            completed = subprocess.run(
                ["python3", "-m", "unittest", "discover", "-s", temporary],
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("FAIL: test_failure_reaches_the_runner", completed.stderr)

    def test_tampered_coverage_report_fails_manifest_verification(self) -> None:
        boundary = ROOT / ".cache/ci/reports"
        boundary.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=boundary) as temporary:
            report = Path(temporary)
            (report / "platform.txt").write_text(
                "kernel=fixture\nmachine=fixture\nlanguage=rust\narchitecture_assertion=local\n",
                encoding="utf-8",
            )
            (report / "test.log").write_text("2 passed\n", encoding="utf-8")
            (report / "coverage.txt").write_text(
                "golden_event_unit.rs 100%\nTOTAL 100%\n", encoding="utf-8"
            )
            (report / "coverage.lcov").write_text(
                "SF:golden_event_unit.rs\nDA:1,1\nend_of_record\n", encoding="utf-8"
            )
            write = subprocess.run(
                [
                    "python3",
                    "scripts/ci_report_manifest.py",
                    "write",
                    "--report-dir",
                    str(report),
                    "--language",
                    "rust",
                    "--architecture",
                    "local",
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertEqual(write.returncode, 0, write.stderr)
            with (report / "coverage.txt").open("a", encoding="utf-8") as handle:
                handle.write("tampered\n")
            verify = subprocess.run(
                [
                    "python3",
                    "scripts/ci_report_manifest.py",
                    "verify",
                    "--report-dir",
                    str(report),
                    "--language",
                    "rust",
                    "--architecture",
                    "local",
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(verify.returncode, 0)
        self.assertIn("sizes, or SHA-256 hashes differ", verify.stderr)

    def test_nested_report_entry_fails_manifest_verification(self) -> None:
        boundary = ROOT / ".cache/ci/reports"
        boundary.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=boundary) as temporary:
            report = Path(temporary)
            (report / "platform.txt").write_text(
                "kernel=fixture\nmachine=fixture\nlanguage=rust\narchitecture_assertion=local\n",
                encoding="utf-8",
            )
            (report / "test.log").write_text("2 passed\n", encoding="utf-8")
            (report / "coverage.txt").write_text(
                "golden_event_unit.rs 100%\nTOTAL 100%\n", encoding="utf-8"
            )
            (report / "coverage.lcov").write_text(
                "SF:golden_event_unit.rs\nDA:1,1\nend_of_record\n", encoding="utf-8"
            )
            nested = report / "unexpected"
            nested.mkdir()
            (nested / "oversized-bypass.bin").write_bytes(b"hostile")
            completed = subprocess.run(
                [
                    "python3",
                    "scripts/ci_report_manifest.py",
                    "write",
                    "--report-dir",
                    str(report),
                    "--language",
                    "rust",
                    "--architecture",
                    "local",
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("unexpected=['unexpected']", completed.stderr)

    def test_oversized_manifest_fails_before_upload(self) -> None:
        boundary = ROOT / ".cache/ci/reports"
        boundary.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=boundary) as temporary:
            report = Path(temporary)
            (report / "platform.txt").write_text(
                "kernel=fixture\nmachine=fixture\nlanguage=rust\narchitecture_assertion=local\n",
                encoding="utf-8",
            )
            (report / "test.log").write_text("2 passed\n", encoding="utf-8")
            (report / "coverage.txt").write_text(
                "golden_event_unit.rs 100%\nTOTAL 100%\n", encoding="utf-8"
            )
            (report / "coverage.lcov").write_text(
                "SF:golden_event_unit.rs\nDA:1,1\nend_of_record\n", encoding="utf-8"
            )
            write = subprocess.run(
                [
                    "python3",
                    "scripts/ci_report_manifest.py",
                    "write",
                    "--report-dir",
                    str(report),
                    "--language",
                    "rust",
                    "--architecture",
                    "local",
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertEqual(write.returncode, 0, write.stderr)
            (report / "manifest.json").write_bytes(b" " * (64 * 1024 + 1))
            verify = subprocess.run(
                [
                    "python3",
                    "scripts/ci_report_manifest.py",
                    "verify",
                    "--report-dir",
                    str(report),
                    "--language",
                    "rust",
                    "--architecture",
                    "local",
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(verify.returncode, 0)
        self.assertIn("report manifest has invalid size", verify.stderr)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--quiet", action="store_true")
    arguments = parser.parse_args()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(CiAcceptanceSelfTest)
    result = unittest.TextTestRunner(verbosity=1 if arguments.quiet else 2).run(suite)
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
