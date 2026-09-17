#!/usr/bin/env python3
"""Exercise the public swarm task command and the preserved campaign boundary."""

from __future__ import annotations

import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[2]
CAMPAIGN = Path("docs/campaigns/swarm-demo")


def copy_file(repository: Path, name: str | Path) -> None:
    destination = repository / name
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(ROOT / name, destination)


def formatter(repository: Path):
    spec = importlib.util.spec_from_file_location("ci_format", repository / "scripts/ci_format.py")
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class FoundationTests(unittest.TestCase):
    def test_original_plan_validator_runs_on_preserved_sources(self) -> None:
        result = subprocess.run(
            [sys.executable, str(CAMPAIGN / "source-v1/tools/validate_plan.py")],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        report = json.loads(result.stdout)
        self.assertEqual(report["handoff_validation"], "PASS")
        self.assertEqual(report["tasks"], 40)
        self.assertEqual(report["product_tests"], "NOT_RUN")

    def test_scope_guard_rejects_protected_edits_and_runtime_dependencies(self) -> None:
        cache = ROOT / ".cache/swarm-foundation"
        cache.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="scope-", dir=cache) as temporary:
            repository = Path(temporary)
            protection = json.loads((ROOT / CAMPAIGN / "protected-paths.json").read_text())
            for entry in protection["files"]:
                copy_file(repository, entry["path"])
            for name in (
                "tests/swarm/scope_guard.py",
                "services/hub/src/mission/local_database.rs",
                "justfile",
                CAMPAIGN / "protected-paths.json",
                CAMPAIGN / "evidence/engram-catalog-5d808cbf.json.raw",
                CAMPAIGN / "evidence/shared-catalog-image-teaching-order.json",
            ):
                if (ROOT / name).exists():
                    copy_file(repository, name)
            refresh = json.loads(
                (ROOT / CAMPAIGN / "evidence/shared-catalog-image-teaching-order.json").read_text()
            )
            for change in refresh["changes"]:
                copy_file(repository, change["path"])

            def run_guard():
                return subprocess.run(
                    [sys.executable, "tests/swarm/scope_guard.py"],
                    cwd=repository,
                    capture_output=True,
                    text=True,
                    check=False,
                )

            clean = run_guard()
            self.assertEqual(clean.returncode, 0, clean.stderr)
            self.assertIn("SWARM_SCOPE_PASS", clean.stdout)
            for name, reason in (
                ("specs/homewalk-demo/v1/manifest.json", "PROTECTED_PATH_CHANGED"),
                (
                    CAMPAIGN / "evidence/engram-catalog-5d808cbf.json.raw",
                    "ORIGINAL_CATALOG_CHANGED",
                ),
                (
                    CAMPAIGN / "evidence/shared-catalog-image-teaching-order.json",
                    "CATALOG_REFRESH_CHANGED",
                ),
                ("services/hub/src/homewalk/app_source_material.rs", "PROTECTED_PATH_CHANGED"),
                ("services/hub/src/mission/local_database.rs", "FORBIDDEN_DEPENDENCY"),
                ("Cargo.lock", "SHARED_PATH_CHANGED"),
                ("crates/engram-version/src/lib.rs", "SHARED_PATH_CHANGED"),
                (
                    "services/hub/tests/homewalk/current_consent_original_fixture.rs",
                    "PROTECTED_PATH_CHANGED",
                ),
            ):
                with self.subTest(tampered=name):
                    path = repository / name
                    original = path.read_bytes()
                    path.write_bytes(original + b"\n")
                    rejected = run_guard()
                    self.assertNotEqual(rejected.returncode, 0)
                    self.assertIn(reason, rejected.stderr)
                    path.write_bytes(original)
            installed = repository / "ui/swarm/node_modules"
            installed.mkdir(parents=True)
            (installed / "typescript").symlink_to(repository / "installed-typescript")
            installed_result = run_guard()
            self.assertEqual(installed_result.returncode, 0, installed_result.stderr)
            source_link = repository / "ui/swarm/forbidden-source.ts"
            source_link.symlink_to(repository / "outside-source.ts")
            linked_result = run_guard()
            self.assertNotEqual(linked_result.returncode, 0)
            self.assertIn("FORBIDDEN_SYMLINK", linked_result.stderr)
            source_link.unlink()
            outside = repository / "outside-install"
            installed.rename(outside)
            installed.symlink_to(outside, target_is_directory=True)
            linked_install = run_guard()
            self.assertNotEqual(linked_install.returncode, 0)
            self.assertIn("FORBIDDEN_SYMLINK", linked_install.stderr)
            installed.unlink()
            outside.rename(installed)
            graph = repository / "Engram_Agent_Task_Graph_v1.0.yaml"
            original = graph.read_bytes()
            graph.write_bytes(original + b"\n")
            result = run_guard()
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("PROTECTED_PATH_CHANGED", result.stderr)
            graph.write_bytes(original)
            runtime = repository / "python/engram_swarm/blocked.py"
            runtime.parent.mkdir(parents=True)
            runtime.write_text("import homewalk\n")
            result = run_guard()
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("FORBIDDEN_DEPENDENCY", result.stderr)
            runtime.unlink()
            with (repository / "justfile").open("a") as stream:
                stream.write("\nswarm-up: homewalk-up\n    python ../Homewalk/run.py\n")
            result = run_guard()
            self.assertNotEqual(result.returncode, 0)
            self.assertIn("FORBIDDEN_DEPENDENCY", result.stderr)

    def test_current_scope_and_protected_bytes(self) -> None:
        result = subprocess.run(
            [sys.executable, "tests/swarm/scope_guard.py"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("SWARM_SCOPE_PASS", result.stdout)

    def test_original_handoff_bytes_are_excluded_but_unlisted_sources_are_formatted(self) -> None:
        prefix = str(CAMPAIGN / "source-v1") + "/"
        paths = {
            prefix + "tools/validate_plan.py",
            prefix + "MANIFEST.json",
            prefix + "VALIDATION_RESULT.json",
            prefix + "unlisted.py",
            prefix + "unlisted.json",
            str(CAMPAIGN / "source-v1-import.json"),
        }
        python_paths, prettier_paths, _ = formatter(ROOT).formatter_inputs(paths, paths)
        self.assertEqual(python_paths, [prefix + "unlisted.py"])
        self.assertEqual(prettier_paths, [prefix + "unlisted.json"])

    def test_changed_handoff_or_receipt_fails_the_format_gate(self) -> None:
        cache = ROOT / ".cache/swarm-foundation"
        cache.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="source-", dir=cache) as temporary:
            repository = Path(temporary)
            for name in (CAMPAIGN / "source-v1", Path("docs/campaigns/persistent-memory/sources")):
                shutil.copytree(ROOT / name, repository / name)
            copy_file(repository, "scripts/ci_format.py")
            copy_file(repository, CAMPAIGN / "source-v1-import.json")
            subprocess.run(["git", "init", "-q", "-b", "main"], cwd=repository, check=True)
            subprocess.run(
                [
                    "git",
                    "-c",
                    "core.hooksPath=/dev/null",
                    "-c",
                    "user.name=Swarm fixture",
                    "-c",
                    "user.email=swarm@example.invalid",
                    "commit",
                    "--allow-empty",
                    "-qm",
                    "fixture",
                ],
                cwd=repository,
                check=True,
            )
            for name in (
                "source-v1/tools/validate_plan.py",
                "source-v1/MANIFEST.json",
                "source-v1/VALIDATION_RESULT.json",
                "source-v1/USER_HANDOFF.txt",
                "source-v1-import.json",
            ):
                with self.subTest(tampered=name):
                    path = repository / CAMPAIGN / name
                    original = path.read_bytes()
                    path.write_bytes(original + b"\n")
                    result = subprocess.run(
                        [sys.executable, "scripts/ci_format.py", "--write"],
                        cwd=repository,
                        capture_output=True,
                        text=True,
                        check=False,
                        env={**os.environ, "ENGRAM_CI_BASE_REF": ""},
                    )
                    # A source error must occur before any formatter can rewrite bytes.
                    self.assertNotEqual(result.returncode, 0)
                    self.assertIn("mismatch", result.stderr)
                    self.assertEqual(path.read_bytes(), original + b"\n")
                    path.write_bytes(original)
            imported_tools = repository / CAMPAIGN / "source-v1/tools"
            outside = repository / "other-tools"
            imported_tools.rename(outside)
            imported_tools.symlink_to(outside, target_is_directory=True)
            with self.assertRaisesRegex(RuntimeError, "symlink"):
                formatter(repository).formatter_inputs(set(), set())

    def test_implemented_suite_runs_and_preserves_terminal_exit(self) -> None:
        cache = ROOT / ".cache/swarm-foundation"
        cache.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="dispatch-", dir=cache) as temporary:
            repository = Path(temporary)
            for name in (
                "justfile",
                "tools/swarm/task_test.py",
                "docs/campaigns/swarm-demo/source-v1/TASKS.jsonl",
            ):
                path = repository / name
                path.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(ROOT / name, path)
            suite = repository / "tests/swarm/test_foundation.py"
            suite.parent.mkdir(parents=True)
            missing = subprocess.run(
                ["just", "swarm-test", "SW-00"],
                cwd=repository,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(missing.returncode, 3)
            self.assertIn("NOT_IMPLEMENTED: SW-00", missing.stderr)
            for code in (0, 37):
                with self.subTest(exit_code=code):
                    suite.write_text(f"print('ACTUAL_SUITE_RAN')\nraise SystemExit({code})\n")
                    result = subprocess.run(
                        ["just", "swarm-test", "SW-00"],
                        cwd=repository,
                        capture_output=True,
                        text=True,
                        check=False,
                    )
                    self.assertEqual(result.returncode, code, result.stderr)
                    self.assertIn("ACTUAL_SUITE_RAN", result.stdout)

    def test_known_unimplemented_target_fails_explicitly(self) -> None:
        cache = ROOT / ".cache/swarm-foundation"
        cache.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(prefix="missing-", dir=cache) as temporary:
            repository = Path(temporary)
            for name in ("tools/swarm/task_test.py", CAMPAIGN / "source-v1/TASKS.jsonl"):
                copy_file(repository, name)
            result = subprocess.run(
                [sys.executable, str(repository / "tools/swarm/task_test.py"), "SW-01"],
                cwd=repository,
                capture_output=True,
                text=True,
                check=False,
            )
        self.assertEqual(result.returncode, 3)
        self.assertIn("NOT_IMPLEMENTED: SW-01", result.stderr)

    def test_unknown_target_is_rejected(self) -> None:
        result = subprocess.run(
            [sys.executable, str(ROOT / "tools/swarm/task_test.py"), "SW-999"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("UNKNOWN_TARGET", result.stderr)

    def test_recipe_treats_target_as_data(self) -> None:
        result = subprocess.run(
            ["just", "swarm-test", "SW-00; printf SHELL_WAS_EXECUTED"],
            cwd=ROOT,
            capture_output=True,
            text=True,
            check=False,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("UNKNOWN_TARGET", result.stderr)
        self.assertEqual(result.stdout, "")


if __name__ == "__main__":
    unittest.main(verbosity=2)
