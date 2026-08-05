#!/usr/bin/env python3
"""Exercise Engram release, build, protocol, and health-version contracts."""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python"))
from engram import version as version_module  # noqa: E402


PLACEHOLDER_TASKS = {
    "engram-hub": "M1-006",
    "engram-inspector": "M2-009",
    "engram-model-gateway": "M4-002",
    "engram-temporal-worker": "M9-003",
}


def run(
    *arguments: str,
    cwd: Path = ROOT,
    environment: dict[str, str] | None = None,
    check: bool = True,
) -> subprocess.CompletedProcess[str]:
    completed = subprocess.run(
        list(arguments),
        cwd=cwd,
        env=environment,
        check=False,
        capture_output=True,
        text=True,
    )
    if check and completed.returncode != 0:
        raise AssertionError(
            f"{' '.join(arguments)} failed ({completed.returncode}): "
            f"{completed.stderr or completed.stdout}"
        )
    return completed


class StaticVersionContracts(unittest.TestCase):
    def test_public_release_versions_are_consistent_semver(self) -> None:
        expected = (ROOT / "VERSION").read_text(encoding="utf-8").strip()
        metadata = version_module.load_static_metadata(ROOT)
        workspace_cargo = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
        crate_cargo = tomllib.loads(
            (ROOT / "crates/engram-version/Cargo.toml").read_text(encoding="utf-8")
        )
        python_project = tomllib.loads((ROOT / "pyproject.toml").read_text(encoding="utf-8"))
        python_package = tomllib.loads(
            (ROOT / "python/engram/pyproject.toml").read_text(encoding="utf-8")
        )
        node_project = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))

        self.assertEqual(expected, metadata.release_version)
        self.assertEqual(expected, workspace_cargo["workspace"]["package"]["version"])
        self.assertTrue(crate_cargo["package"]["version"]["workspace"])
        self.assertEqual(expected, python_project["project"]["version"])
        self.assertEqual(expected, python_package["project"]["version"])
        self.assertEqual(expected, node_project["version"])
        version_module.parse_semver(expected, field="VERSION")
        self.assertNotIn("+", expected)
        self.assertIn(expected, (ROOT / "CHANGELOG.md").read_text(encoding="utf-8"))

    def test_database_schema_version_matches_immutable_migrations(self) -> None:
        metadata = version_module.load_static_metadata(ROOT)
        manifest_lines = [
            line
            for line in (ROOT / "db/migrations/manifest.sha256")
            .read_text(encoding="utf-8")
            .splitlines()
            if line
        ]
        versions: list[int] = []
        for line in manifest_lines:
            match = re.fullmatch(r"[0-9a-f]{64}  ([0-9]{4})_[a-z0-9_]+\.sql", line)
            self.assertIsNotNone(match, f"malformed migration receipt: {line}")
            assert match is not None
            versions.append(int(match.group(1)))
        self.assertEqual(versions, list(range(1, len(versions) + 1)))
        self.assertEqual(metadata.database_schema_version, versions[-1])

    def test_emp_metadata_matches_draft_contract_without_claiming_release(self) -> None:
        metadata = version_module.load_static_metadata(ROOT)
        packages = set()
        for path in sorted((ROOT / "proto/engram/v1").glob("*.proto")):
            match = re.search(r"^package engram\.v([0-9]+);$", path.read_text(), re.MULTILINE)
            self.assertIsNotNone(match, f"missing package in {path}")
            assert match is not None
            packages.add(int(match.group(1)))
        self.assertEqual(packages, {metadata.emp.compatible_major})

        entries = [
            json.loads(line)
            for line in (ROOT / "proto/compatibility/draft-baselines/manifest.jsonl")
            .read_text(encoding="utf-8")
            .splitlines()
            if line
        ]
        self.assertTrue(entries)
        self.assertEqual(entries[-1]["sequence"], 1)
        self.assertEqual(entries[-1]["stability"], metadata.emp.stability)
        self.assertFalse(entries[-1]["released"])
        self.assertTrue(metadata.emp.current.endswith("-draft.1"))

    def test_placeholder_health_and_version_endpoints_match_release(self) -> None:
        release = version_module.load_static_metadata(ROOT).release_version
        for service, task in PLACEHOLDER_TASKS.items():
            root = ROOT / "deploy/compose/placeholders" / service
            health = json.loads((root / "healthz").read_text(encoding="utf-8"))
            version = json.loads((root / "version").read_text(encoding="utf-8"))
            self.assertEqual(
                health,
                {
                    "service": service,
                    "healthy": True,
                    "implemented": False,
                    "status": "NOT_IMPLEMENTED",
                    "task": task,
                    "version": release,
                },
            )
            self.assertEqual(
                version,
                {
                    "service": service,
                    "implemented": False,
                    "release_version": release,
                },
            )

    def test_protocol_compatibility_is_fail_closed(self) -> None:
        metadata = version_module.load_static_metadata(ROOT)
        self.assertEqual(
            version_module.ensure_protocol_compatible("1.999.0", metadata),
            (1, 999, 0),
        )
        with self.assertRaisesRegex(
            version_module.ProtocolCompatibilityError,
            "ENGRAM_PROTOCOL_VERSION_MISMATCH",
        ):
            version_module.ensure_protocol_compatible("2.0.0", metadata)
        with self.assertRaisesRegex(
            version_module.ProtocolCompatibilityError,
            "ENGRAM_PROTOCOL_VERSION_INVALID",
        ):
            version_module.ensure_protocol_compatible("01.0.0", metadata)
        with self.assertRaisesRegex(
            version_module.ProtocolCompatibilityError,
            "ENGRAM_PROTOCOL_VERSION_INVALID",
        ) as oversized:
            version_module.ensure_protocol_compatible("x" * 10_000, metadata)
        self.assertLess(len(str(oversized.exception)), 180)

    def test_model_and_policy_versions_are_honestly_empty(self) -> None:
        metadata = version_module.load_static_metadata(ROOT)
        self.assertEqual(metadata.model_versions, ())
        self.assertEqual(metadata.policy_versions, ())

        with tempfile.TemporaryDirectory(prefix="engram-version-invalid-model-") as directory:
            root = Path(directory)
            (root / "config").mkdir()
            shutil.copy2(ROOT / "VERSION", root / "VERSION")
            contents = (ROOT / "config/version-metadata.toml").read_text(encoding="utf-8")
            (root / "config/version-metadata.toml").write_text(
                contents.replace("model_versions = []", 'model_versions = ["not-semver"]'),
                encoding="utf-8",
            )
            with self.assertRaisesRegex(
                version_module.VersionMetadataError,
                "model_versions must be a canonical SemVer",
            ):
                version_module.load_static_metadata(root)


class RuntimeVersionContracts(unittest.TestCase):
    def test_source_cli_reports_complete_deterministic_json(self) -> None:
        sha = run("git", "rev-parse", "--verify", "HEAD").stdout.strip()
        environment = {
            **os.environ,
            "ENGRAM_BUILD_GIT_SHA": sha,
            "ENGRAM_BUILD_GIT_DIRTY": "0",
            "SOURCE_DATE_EPOCH": "1785925800",
        }
        completed = run(str(ROOT / "engram"), "version", "--json", environment=environment)
        document = json.loads(completed.stdout)
        self.assertEqual(document["release_version"], "0.1.0-dev.0")
        self.assertEqual(document["build_version"], f"0.1.0-dev.0+g{sha[:12]}")
        self.assertEqual(document["git_sha"], sha)
        self.assertFalse(document["git_dirty"])
        self.assertEqual(document["build_timestamp"], "2026-08-05T10:30:00Z")
        self.assertEqual(document["build_timestamp_unix_seconds"], 1_785_925_800)
        self.assertEqual(document["emp"]["stability"], "DRAFT_NOT_RELEASED")
        self.assertEqual(document["database_schema_version"], 3)
        self.assertEqual(document["model_versions"], [])
        self.assertEqual(document["policy_versions"], [])

    def test_dirty_tree_marker_uses_real_git_state(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-version-dirty-") as directory:
            root = Path(directory)
            (root / "config").mkdir()
            shutil.copy2(ROOT / "VERSION", root / "VERSION")
            shutil.copy2(
                ROOT / "config/version-metadata.toml",
                root / "config/version-metadata.toml",
            )
            run("git", "init", "--quiet", cwd=root)
            run("git", "add", "VERSION", "config/version-metadata.toml", cwd=root)
            commit_environment = {
                **os.environ,
                "GIT_AUTHOR_NAME": "Engram Test",
                "GIT_AUTHOR_EMAIL": "engram-test@example.invalid",
                "GIT_COMMITTER_NAME": "Engram Test",
                "GIT_COMMITTER_EMAIL": "engram-test@example.invalid",
            }
            run(
                "git",
                "commit",
                "--quiet",
                "-m",
                "fixture",
                cwd=root,
                environment=commit_environment,
            )
            build_environment = {"SOURCE_DATE_EPOCH": "0"}
            clean = version_module.collect_build_info(root, build_environment)
            self.assertFalse(clean.git_dirty)
            self.assertFalse(clean.build_version.endswith(".dirty"))

            (root / "untracked-source.txt").write_text("dirty\n", encoding="utf-8")
            dirty = version_module.collect_build_info(root, build_environment)
            self.assertTrue(dirty.git_dirty)
            self.assertTrue(dirty.build_version.endswith(".dirty"))
            self.assertEqual(dirty.git_sha, clean.git_sha)

    def test_rust_build_embeds_real_dirty_tree_marker(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-version-rust-dirty-") as directory:
            root = Path(directory)
            (root / "crates").mkdir()
            (root / "config").mkdir()
            shutil.copytree(ROOT / "crates/engram-version", root / "crates/engram-version")
            shutil.copy2(ROOT / "VERSION", root / "VERSION")
            shutil.copy2(
                ROOT / "config/version-metadata.toml",
                root / "config/version-metadata.toml",
            )
            (root / ".gitignore").write_text("target/\n", encoding="utf-8")
            (root / "Cargo.toml").write_text(
                """[workspace]
resolver = "2"
members = ["crates/engram-version"]

[workspace.package]
edition = "2021"
license = "Apache-2.0"
repository = "https://github.com/generalrobotics/engram"
version = "0.1.0-dev.0"

[workspace.lints.rust]
unsafe_code = "forbid"

[workspace.lints.clippy]
all = "deny"
pedantic = "warn"
""",
                encoding="utf-8",
            )
            # A clean checkout must not inherit a warm Cargo cache from a prior
            # workspace build. Resolve and fetch the exact temporary lock once,
            # then keep every identity build below offline and locked.
            run("cargo", "generate-lockfile", cwd=root)
            run("cargo", "fetch", "--locked", cwd=root)
            run("git", "init", "--quiet", cwd=root)
            run("git", "add", ".", cwd=root)
            commit_environment = {
                **os.environ,
                "GIT_AUTHOR_NAME": "Engram Test",
                "GIT_AUTHOR_EMAIL": "engram-test@example.invalid",
                "GIT_COMMITTER_NAME": "Engram Test",
                "GIT_COMMITTER_EMAIL": "engram-test@example.invalid",
            }
            run(
                "git",
                "commit",
                "--quiet",
                "-m",
                "fixture",
                cwd=root,
                environment=commit_environment,
            )
            expected_sha = run("git", "rev-parse", "--verify", "HEAD", cwd=root).stdout.strip()
            (root / "untracked-source.txt").write_text("dirty\n", encoding="utf-8")
            build_environment = {
                **os.environ,
                "CARGO_TARGET_DIR": str(root / "target"),
                "SOURCE_DATE_EPOCH": "0",
            }
            build_environment.pop("ENGRAM_BUILD_GIT_SHA", None)
            build_environment.pop("ENGRAM_BUILD_GIT_DIRTY", None)
            compiled = run(
                "cargo",
                "run",
                "--quiet",
                "--offline",
                "--locked",
                "-p",
                "engram-version",
                "--",
                "version",
                "--json",
                cwd=root,
                environment=build_environment,
            )
            document = json.loads(compiled.stdout)
            self.assertEqual(document["git_sha"], expected_sha)
            self.assertTrue(document["git_dirty"])
            self.assertTrue(document["build_version"].endswith(".dirty"))
            self.assertEqual(document["build_timestamp"], "1970-01-01T00:00:00Z")

            # Release builders commonly consume a source archive without a
            # .git directory. Validated overrides must keep that build exact
            # instead of silently emitting an unknown identity.
            shutil.rmtree(root / ".git")
            shutil.rmtree(root / "target")
            unidentified_environment = dict(build_environment)
            unidentified_environment.pop("ENGRAM_BUILD_GIT_SHA", None)
            unidentified_environment.pop("ENGRAM_BUILD_GIT_DIRTY", None)
            unidentified = run(
                "cargo",
                "check",
                "--quiet",
                "--offline",
                "--locked",
                "-p",
                "engram-version",
                cwd=root,
                environment=unidentified_environment,
                check=False,
            )
            self.assertNotEqual(unidentified.returncode, 0)
            self.assertIn(
                "git rev-parse --verify HEAD failed",
                unidentified.stderr,
            )

            archive_sha = "a" * 40
            archive_environment = {
                **build_environment,
                "ENGRAM_BUILD_GIT_SHA": archive_sha,
                "ENGRAM_BUILD_GIT_DIRTY": "0",
                "SOURCE_DATE_EPOCH": "1",
            }
            archived = run(
                "cargo",
                "run",
                "--quiet",
                "--offline",
                "--locked",
                "-p",
                "engram-version",
                "--",
                "version",
                "--json",
                cwd=root,
                environment=archive_environment,
            )
            archived_document = json.loads(archived.stdout)
            self.assertEqual(archived_document["git_sha"], archive_sha)
            self.assertFalse(archived_document["git_dirty"])
            self.assertEqual(
                archived_document["build_version"],
                f"0.1.0-dev.0+g{archive_sha[:12]}",
            )
            self.assertEqual(archived_document["build_timestamp"], "1970-01-01T00:00:01Z")

    def test_cli_rejects_incompatible_major_and_malformed_build_inputs(self) -> None:
        incompatible = run(
            str(ROOT / "engram"),
            "version",
            "--check-protocol",
            "2.0.0",
            check=False,
        )
        self.assertEqual(incompatible.returncode, 3)
        self.assertIn("ENGRAM_PROTOCOL_VERSION_MISMATCH", incompatible.stderr)

        environment = {
            **os.environ,
            "ENGRAM_BUILD_GIT_SHA": "not-a-sha",
            "ENGRAM_BUILD_GIT_DIRTY": "0",
            "SOURCE_DATE_EPOCH": "0",
        }
        malformed = run(
            str(ROOT / "engram"),
            "version",
            "--json",
            environment=environment,
            check=False,
        )
        self.assertEqual(malformed.returncode, 4)
        self.assertIn("ENGRAM_VERSION_METADATA_INVALID", malformed.stderr)
        self.assertNotIn("Traceback", malformed.stderr)

        invalid_dirty_environment = {
            **os.environ,
            "ENGRAM_BUILD_GIT_SHA": run("git", "rev-parse", "HEAD").stdout.strip(),
            "ENGRAM_BUILD_GIT_DIRTY": "false",
            "SOURCE_DATE_EPOCH": "0",
        }
        invalid_dirty = run(
            str(ROOT / "engram"),
            "version",
            "--json",
            environment=invalid_dirty_environment,
            check=False,
        )
        self.assertEqual(invalid_dirty.returncode, 4)
        self.assertIn("ENGRAM_BUILD_GIT_DIRTY must be exactly 0 or 1", invalid_dirty.stderr)
        self.assertNotIn("Traceback", invalid_dirty.stderr)

        invalid_timestamp_environment = {
            **os.environ,
            "ENGRAM_BUILD_GIT_SHA": run("git", "rev-parse", "HEAD").stdout.strip(),
            "ENGRAM_BUILD_GIT_DIRTY": "0",
            "SOURCE_DATE_EPOCH": "00",
        }
        invalid_timestamp = run(
            str(ROOT / "engram"),
            "version",
            "--json",
            environment=invalid_timestamp_environment,
            check=False,
        )
        self.assertEqual(invalid_timestamp.returncode, 4)
        self.assertIn("canonical non-negative integer", invalid_timestamp.stderr)
        self.assertNotIn("Traceback", invalid_timestamp.stderr)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--static", action="store_true")
    arguments = parser.parse_args()
    loader = unittest.defaultTestLoader
    suite = loader.loadTestsFromTestCase(StaticVersionContracts)
    if not arguments.static:
        suite.addTests(loader.loadTestsFromTestCase(RuntimeVersionContracts))
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    if result.wasSuccessful():
        kind = "static" if arguments.static else "complete"
        print(f"Version contract {kind} checks passed.")
        return 0
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
