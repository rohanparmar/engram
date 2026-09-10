#!/usr/bin/env python3
"""Exercise the native source-review gate through its public CLI and real Git."""

from __future__ import annotations

import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/native_source_review.py"


class NativeSourceReviewTest(unittest.TestCase):
    def setUp(self) -> None:
        self.temp = tempfile.TemporaryDirectory(prefix="engram-source-review-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.checkout = self.root / "checkout"
        self.checkout.mkdir()
        self.git("init", "-q")
        registry = self.checkout / "dimos/robot/all_blueprints.py"
        registry.parent.mkdir(parents=True)
        registry.write_text("raise RuntimeError('upstream must never execute')\n")
        (self.checkout / "README.md").write_text("Synthetic source fixture.\n")
        self.git("add", ".")
        self.git(
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "fixture",
        )
        self.commit = self.git("rev-parse", "HEAD")
        self.bundle = self.root / "bundle"
        (self.bundle / "tasks").mkdir(parents=True)
        self.baseline = {
            "dimos": {
                "commit": self.commit,
                "tree": self.git("rev-parse", "HEAD^{tree}"),
                "registry_blob": self.git("rev-parse", "HEAD:dimos/robot/all_blueprints.py"),
            }
        }
        self.write_json(self.bundle / "baseline.json", self.baseline)
        self.capability = {"id": "CAP-RT-01", "task_ids": ["NP-RT-01"]}
        self.task = {
            "id": "NP-RT-01",
            "capability_ids": ["CAP-RT-01"],
            "target_paths_proposed": ["runtime/registry.py", "tests/native/registry_test.py"],
            "proposed_test_selector": "python3 tests/native/registry_test.py",
            "test_command_status": "PROPOSED_NOT_IMPLEMENTED",
        }
        self.write_json(self.bundle / "capabilities.jsonl", self.capability)
        self.write_json(self.bundle / "tasks/agent_tasks.jsonl", self.task)
        self.reviewed = self.root / "reviewed.json"
        self.document = {
            "schema_version": "engram.native-source-review/v1",
            "upstream_commit": self.commit,
            "files": {},
        }
        for path, disposition in [
            ("README.md", "DOCUMENTATION"),
            ("dimos/robot/all_blueprints.py", "IMPLEMENT"),
        ]:
            self.document["files"][path] = {
                "blob_sha": self.git("rev-parse", "HEAD:" + path),
                "disposition": disposition,
                "owner": "runtime integration",
                "reviewer": "source fixture reviewer",
                "reason": "Explicit fixture review plan",
                "capability_ids": ["CAP-RT-01"],
                "task_ids": ["NP-RT-01"],
                "native_targets": ["runtime/registry.py"],
                "test_plan_refs": [
                    {
                        "task_id": "NP-RT-01",
                        "selector": "python3 tests/native/registry_test.py",
                        "status": "PROPOSED_NOT_IMPLEMENTED",
                    }
                ],
            }
        self.write_json(self.reviewed, self.document)
        self.output = self.root / "output"

    def git(self, *args: str) -> str:
        return subprocess.check_output(
            ["git", "-C", str(self.checkout), *args], stderr=subprocess.PIPE, text=True
        ).strip()

    @staticmethod
    def write_json(path: Path, value: object) -> None:
        path.write_text(json.dumps(value) + "\n")

    def run_cli(self, write_document: bool = True) -> subprocess.CompletedProcess[str]:
        if write_document:
            self.write_json(self.reviewed, self.document)
        return subprocess.run(
            [
                sys.executable,
                str(SCRIPT),
                "--checkout",
                str(self.checkout),
                "--bundle",
                str(self.bundle),
                "--reviewed",
                str(self.reviewed),
                "--out",
                str(self.output),
            ],
            capture_output=True,
            text=True,
            timeout=15,
            check=False,
        )

    def test_invalid_review_rows_never_count_as_complete(self) -> None:
        original = json.loads(json.dumps(self.document))
        path = "dimos/robot/all_blueprints.py"
        changes = {
            "stale_blob": {"blob_sha": "0" * 40},
            "unknown_disposition": {"disposition": "DONE"},
            "unapproved_exclusion": {"disposition": "APPROVED_LEGACY"},
            "anonymous_owner": {"owner": " "},
            "anonymous_reviewer": {"reviewer": ""},
            "unknown_capability": {"capability_ids": ["CAP-MISSING"]},
            "unknown_task": {"task_ids": ["NP-MISSING"]},
            "unmapped_target": {"native_targets": ["runtime/invented.py"]},
            "missing_plan": {"test_plan_refs": []},
            "fabricated_selector": {
                "test_plan_refs": [
                    {
                        "task_id": "NP-RT-01",
                        "selector": "echo passed",
                        "status": "PROPOSED_NOT_IMPLEMENTED",
                    }
                ]
            },
            "invented_pass": {
                "test_plan_refs": [
                    {
                        "task_id": "NP-RT-01",
                        "selector": "python3 tests/native/registry_test.py",
                        "status": "PASS",
                    }
                ]
            },
            "unknown_field": {"review_everything_under_prefix": True},
            "malformed_annotations": {"source_anchors": "all files reviewed"},
            "malformed_plan_type": {"test_plan_refs": {"status": "PASS"}},
        }
        for name, change in changes.items():
            with self.subTest(name=name):
                self.document = json.loads(json.dumps(original))
                self.document["files"][path].update(change)
                self.output = self.root / name
                result = self.run_cli()
                self.assertNotEqual(result.returncode, 0, result.stdout)

    def test_partial_review_preserves_every_missing_path(self) -> None:
        del self.document["files"]["README.md"]
        result = self.run_cli()
        self.assertEqual(result.returncode, 1, result.stderr)
        report = json.loads((self.output / "source_review_report.json").read_text())
        self.assertEqual(report["reviewed_files"], 1)
        self.assertEqual(
            report["issues"],
            [{"path": "README.md", "issue": "missing per-file reviewed disposition"}],
        )

    def test_prefix_and_extra_paths_cannot_close_source_review(self) -> None:
        row = self.document["files"].pop("dimos/robot/all_blueprints.py")
        self.document["files"]["dimos/robot/"] = row
        result = self.run_cli()
        self.assertEqual(result.returncode, 1, result.stderr)
        report = json.loads((self.output / "source_review_report.json").read_text())
        self.assertEqual(report["reviewed_files"], 1)
        self.assertEqual(len(report["issues"]), 2)

    def test_stale_document_metadata_and_malformed_top_level_are_rejected(self) -> None:
        original = json.loads(json.dumps(self.document))
        for name, change in {
            "tree": {"upstream_tree": "0" * 40},
            "count": {"reviewed_file_count": 99},
            "extra": {"all_reviewed": True},
            "completion": {"implementation_status": "PASS"},
        }.items():
            with self.subTest(name=name):
                self.document = {**original, **change}
                self.output = self.root / name
                result = self.run_cli()
                self.assertNotEqual(result.returncode, 0)
                self.assertNotIn("Traceback", result.stderr)
        self.document = []
        self.output = self.root / "malformed"
        result = self.run_cli()
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn("Traceback", result.stderr)

    def test_changed_baseline_pins_refuse_even_complete_dispositions(self) -> None:
        original = json.loads(json.dumps(self.baseline))
        for field in ["commit", "tree", "registry_blob"]:
            with self.subTest(field=field):
                changed = json.loads(json.dumps(original))
                changed["dimos"][field] = "0" * 40
                self.write_json(self.bundle / "baseline.json", changed)
                self.output = self.root / field
                result = self.run_cli()
                self.assertNotEqual(result.returncode, 0)
                self.assertNotIn("Traceback", result.stderr)

    def test_output_cannot_overwrite_inputs_or_prior_receipt(self) -> None:
        for output in [self.checkout / "new", self.bundle / "new", self.reviewed]:
            with self.subTest(output=output):
                self.output = output
                result = self.run_cli()
                self.assertNotEqual(result.returncode, 0)
        self.output = self.root / "existing"
        self.output.mkdir()
        receipt = self.output / "source_review_report.json"
        receipt.write_text("original receipt")
        result = self.run_cli()
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(receipt.read_text(), "original receipt")
        self.assertEqual(self.git("status", "--porcelain"), "")

    def test_duplicate_json_keys_are_rejected(self) -> None:
        self.reviewed.write_text(json.dumps(self.document)[:-1] + ', "files": {}}')
        result = self.run_cli(write_document=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn("Traceback", result.stderr)

    def test_missing_git_blob_cannot_count_as_actual_source_review(self) -> None:
        blob = self.document["files"]["README.md"]["blob_sha"]
        (self.checkout / ".git/objects" / blob[:2] / blob[2:]).unlink()
        result = self.run_cli()
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn("Traceback", result.stderr)

    def test_symlink_source_is_reviewed_as_blob_without_following_target(self) -> None:
        target = self.checkout / "outside.py"
        target.symlink_to(self.root / "does-not-exist.py")
        self.git("add", "outside.py")
        self.git(
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "symlink",
        )
        self.commit = self.git("rev-parse", "HEAD")
        self.baseline["dimos"]["commit"] = self.commit
        self.baseline["dimos"]["tree"] = self.git("rev-parse", "HEAD^{tree}")
        self.write_json(self.bundle / "baseline.json", self.baseline)
        self.document["upstream_commit"] = self.commit
        self.document["files"]["outside.py"] = {
            **self.document["files"]["README.md"],
            "blob_sha": self.git("rev-parse", "HEAD:outside.py"),
        }
        result = self.run_cli()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((self.root / "does-not-exist.py").exists())

    def test_complete_review_plan_does_not_certify_implementation(self) -> None:
        result = self.run_cli()
        self.assertEqual(result.returncode, 0, result.stderr)
        report = json.loads((self.output / "source_review_report.json").read_text())
        self.assertEqual(report["result"], "SOURCE_REVIEW_PLAN_COMPLETE")
        self.assertEqual(report["tracked_files"], 2)
        self.assertEqual(report["reviewed_files"], 2)
        self.assertEqual(report["implementation_status"], "NOT_ASSESSED")
        self.assertEqual(report["qualification_status"], "NOT_ASSESSED")
        self.assertEqual(self.git("status", "--porcelain"), "")


if __name__ == "__main__":
    unittest.main()
