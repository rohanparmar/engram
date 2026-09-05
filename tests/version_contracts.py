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
from unittest import mock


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


def hostile_git_environment(spoof_root: Path) -> dict[str, str]:
    """Select another repository through every ambient Git control family."""
    spoof_git = spoof_root / ".git"
    injected_config = spoof_root / "ambient.gitconfig"
    injected_config.write_text(
        f"[core]\n\tworktree = {spoof_root}\n\tfilemode = false\n",
        encoding="utf-8",
    )
    return {
        "GIT_DIR": str(spoof_git),
        "GIT_WORK_TREE": str(spoof_root),
        "GIT_COMMON_DIR": str(spoof_git),
        "GIT_INDEX_FILE": str(spoof_git / "index"),
        "GIT_OBJECT_DIRECTORY": str(spoof_git / "objects"),
        "GIT_ALTERNATE_OBJECT_DIRECTORIES": str(spoof_git / "objects"),
        "GIT_NAMESPACE": "hostile",
        "GIT_CEILING_DIRECTORIES": str(spoof_root.parent),
        "GIT_DISCOVERY_ACROSS_FILESYSTEM": "1",
        "GIT_CONFIG_COUNT": "2",
        "GIT_CONFIG_KEY_0": "core.worktree",
        "GIT_CONFIG_VALUE_0": str(spoof_root),
        "GIT_CONFIG_KEY_1": "core.filemode",
        "GIT_CONFIG_VALUE_1": "false",
        "GIT_CONFIG_PARAMETERS": (f"'core.worktree'='{spoof_root}' 'core.filemode'='false'"),
        "GIT_CONFIG_GLOBAL": str(injected_config),
        "GIT_CONFIG_SYSTEM": str(injected_config),
        "GIT_CONFIG_NOSYSTEM": "0",
        "GIT_OPTIONAL_LOCKS": "1",
        "HOME": str(spoof_root),
        "XDG_CONFIG_HOME": str(spoof_root),
    }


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
        self.assertEqual(
            [entry["sequence"] for entry in entries],
            list(range(1, len(entries) + 1)),
        )
        self.assertEqual(entries[-1]["stability"], metadata.emp.stability)
        self.assertFalse(entries[-1]["released"])
        self.assertEqual(metadata.emp.current, "1.0.0-draft.2")
        self.assertEqual(metadata.emp.supported, ("1.0.0-draft.2", "1.0.0-draft.1"))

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
        self.assertEqual(document["database_schema_version"], 32)
        self.assertEqual(document["model_versions"], [])
        self.assertEqual(document["policy_versions"], [])

    def test_dirty_tree_marker_uses_complete_git_state(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-version-dirty-") as directory:
            root = Path(directory)
            (root / "config").mkdir()
            shutil.copy2(ROOT / "VERSION", root / "VERSION")
            shutil.copy2(
                ROOT / "config/version-metadata.toml",
                root / "config/version-metadata.toml",
            )
            (root / "tracked-source.txt").write_text("clean\n", encoding="utf-8")
            run("git", "init", "--quiet", cwd=root)
            run(
                "git",
                "add",
                "VERSION",
                "config/version-metadata.toml",
                "tracked-source.txt",
                cwd=root,
            )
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
            untracked = version_module.collect_build_info(root, build_environment)
            self.assertTrue(untracked.git_dirty)
            self.assertTrue(untracked.build_version.endswith(".dirty"))

            (root / "tracked-source.txt").write_text("dirty\n", encoding="utf-8")
            dirty = version_module.collect_build_info(root, build_environment)
            self.assertTrue(dirty.git_dirty)
            self.assertTrue(dirty.build_version.endswith(".dirty"))
            self.assertEqual(dirty.git_sha, clean.git_sha)

    def test_source_identity_rejects_ambient_repository_spoofing(self) -> None:
        with (
            tempfile.TemporaryDirectory(prefix="engram-version-source-root-") as directory,
            tempfile.TemporaryDirectory(prefix="engram-version-source-spoof-") as spoof_directory,
        ):
            root = Path(directory)
            spoof_root = Path(spoof_directory)
            (root / "config").mkdir()
            shutil.copy2(ROOT / "VERSION", root / "VERSION")
            shutil.copy2(
                ROOT / "config/version-metadata.toml",
                root / "config/version-metadata.toml",
            )
            tracked_source = root / "tracked-source.txt"
            tracked_source.write_text("intended\n", encoding="utf-8")
            (spoof_root / "tracked-source.txt").write_text("spoof\n", encoding="utf-8")
            commit_environment = {
                **os.environ,
                "GIT_AUTHOR_NAME": "Engram Test",
                "GIT_AUTHOR_EMAIL": "engram-test@example.invalid",
                "GIT_COMMITTER_NAME": "Engram Test",
                "GIT_COMMITTER_EMAIL": "engram-test@example.invalid",
            }
            for repository in (root, spoof_root):
                run("git", "init", "--quiet", cwd=repository)
                run("git", "add", ".", cwd=repository)
                run(
                    "git",
                    "commit",
                    "--quiet",
                    "-m",
                    "fixture",
                    cwd=repository,
                    environment=commit_environment,
                )
            intended_sha = run("git", "rev-parse", "HEAD", cwd=root).stdout.strip()
            spoof_sha = run("git", "rev-parse", "HEAD", cwd=spoof_root).stdout.strip()
            self.assertNotEqual(intended_sha, spoof_sha)

            # This is the frozen-head counterexample: -C does not override
            # ambient repository selectors on an ordinary Git invocation.
            selector_environment = {
                **os.environ,
                "GIT_DIR": str(spoof_root / ".git"),
                "GIT_WORK_TREE": str(spoof_root),
            }
            self.assertEqual(
                run(
                    "git",
                    "-C",
                    str(root),
                    "rev-parse",
                    "--verify",
                    "HEAD",
                    environment=selector_environment,
                ).stdout.strip(),
                spoof_sha,
            )

            hostile_environment = hostile_git_environment(spoof_root)
            with mock.patch.dict(os.environ, hostile_environment, clear=False):
                clean = version_module.collect_build_info(
                    root,
                    {"SOURCE_DATE_EPOCH": "0"},
                )
                self.assertEqual(clean.git_sha, intended_sha)
                self.assertFalse(clean.git_dirty)

                tracked_source.write_text("intended dirty\n", encoding="utf-8")
                dirty = version_module.collect_build_info(
                    root,
                    {"SOURCE_DATE_EPOCH": "0"},
                )
                self.assertEqual(dirty.git_sha, intended_sha)
                self.assertTrue(dirty.git_dirty)

                override_sha = "d" * 40
                overridden = version_module.collect_build_info(
                    root,
                    {
                        "ENGRAM_BUILD_GIT_SHA": override_sha,
                        "ENGRAM_BUILD_GIT_DIRTY": "0",
                        "SOURCE_DATE_EPOCH": "1",
                    },
                )
                self.assertEqual(overridden.git_sha, override_sha)
                self.assertFalse(overridden.git_dirty)

    def test_rust_build_refreshes_real_git_identity_incrementally(self) -> None:
        with (
            tempfile.TemporaryDirectory(prefix="engram-version-rust-dirty-") as directory,
            tempfile.TemporaryDirectory(prefix="engram-version-rust-spoof-") as spoof_directory,
            tempfile.TemporaryDirectory(
                prefix="engram-version-rust-linked-parent-"
            ) as linked_parent_directory,
        ):
            primary_root = Path(directory)
            root = primary_root
            spoof_root = Path(spoof_directory)
            (root / "crates").mkdir()
            (root / "config").mkdir()
            (root / "db/migrations").mkdir(parents=True)
            (root / "proto/compatibility/draft-baselines").mkdir(parents=True)
            shutil.copytree(ROOT / "crates/engram-version", root / "crates/engram-version")
            shutil.copy2(ROOT / "VERSION", root / "VERSION")
            shutil.copy2(
                ROOT / "config/version-metadata.toml",
                root / "config/version-metadata.toml",
            )
            shutil.copy2(
                ROOT / "db/migrations/manifest.sha256",
                root / "db/migrations/manifest.sha256",
            )
            shutil.copy2(
                ROOT / "proto/compatibility/draft-baselines/manifest.jsonl",
                root / "proto/compatibility/draft-baselines/manifest.jsonl",
            )
            (root / "tracked-source").mkdir()
            tracked_source = root / "tracked-source/input.txt"
            tracked_source.write_text("clean\n", encoding="utf-8")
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
            run("git", "config", "core.filemode", "true", cwd=root)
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
            base_sha = run("git", "rev-parse", "HEAD", cwd=root).stdout.strip()
            run(
                "git",
                "commit",
                "--quiet",
                "--allow-empty",
                "-m",
                "fixture ref movement",
                cwd=root,
                environment=commit_environment,
            )
            expected_sha = run("git", "rev-parse", "--verify", "HEAD", cwd=root).stdout.strip()

            # Compile from a real linked worktree. Its .git authority is a
            # gitfile, so explicit --git-dir=<root>/.git must dereference it
            # instead of assuming the path is a directory.
            linked_root = Path(linked_parent_directory) / "checkout"
            run(
                "git",
                "worktree",
                "add",
                "--quiet",
                "-b",
                "fixture-linked-worktree",
                str(linked_root),
                expected_sha,
                cwd=primary_root,
            )
            root = linked_root
            tracked_source = root / "tracked-source/input.txt"
            self.assertTrue((root / ".git").is_file())
            self.assertTrue((root / ".git").read_text(encoding="utf-8").startswith("gitdir: "))
            self.assertEqual(
                run("git", "rev-parse", "--verify", "HEAD", cwd=root).stdout.strip(),
                expected_sha,
            )
            symbolic_ref = run("git", "symbolic-ref", "--quiet", "HEAD", cwd=root).stdout.strip()
            loose_ref = Path(
                run(
                    "git",
                    "rev-parse",
                    "--path-format=absolute",
                    "--git-path",
                    symbolic_ref,
                    cwd=root,
                ).stdout.strip()
            )
            run("git", "pack-refs", "--all", "--prune", cwd=root)
            self.assertFalse(loose_ref.exists())

            (spoof_root / "tracked-source.txt").write_text("spoof\n", encoding="utf-8")
            run("git", "init", "--quiet", cwd=spoof_root)
            run("git", "add", ".", cwd=spoof_root)
            run(
                "git",
                "commit",
                "--quiet",
                "-m",
                "spoof fixture",
                cwd=spoof_root,
                environment=commit_environment,
            )
            spoof_sha = run("git", "rev-parse", "HEAD", cwd=spoof_root).stdout.strip()
            self.assertNotEqual(expected_sha, spoof_sha)
            selector_environment = {
                **os.environ,
                "GIT_DIR": str(spoof_root / ".git"),
                "GIT_WORK_TREE": str(spoof_root),
            }
            self.assertEqual(
                run(
                    "git",
                    "-C",
                    str(root),
                    "rev-parse",
                    "--verify",
                    "HEAD",
                    environment=selector_environment,
                ).stdout.strip(),
                spoof_sha,
            )
            hostile_environment = hostile_git_environment(spoof_root)
            with mock.patch.dict(os.environ, hostile_environment, clear=False):
                linked_source = version_module.collect_build_info(
                    root,
                    {"SOURCE_DATE_EPOCH": "0"},
                )
            self.assertEqual(linked_source.git_sha, expected_sha)
            self.assertFalse(linked_source.git_dirty)
            build_environment = {
                **os.environ,
                **hostile_environment,
                "CARGO_TARGET_DIR": str(root / "target"),
                "SOURCE_DATE_EPOCH": "0",
            }
            build_environment.pop("ENGRAM_BUILD_GIT_SHA", None)
            build_environment.pop("ENGRAM_BUILD_GIT_DIRTY", None)

            def compiled_version(
                environment: dict[str, str] = build_environment,
            ) -> dict[str, object]:
                completed = run(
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
                    environment=environment,
                )
                return json.loads(completed.stdout)

            binary = root / "target/debug/engram"
            clean_document = compiled_version()
            self.assertEqual(clean_document["git_sha"], expected_sha)
            self.assertFalse(clean_document["git_dirty"])
            self.assertFalse(clean_document["build_version"].endswith(".dirty"))
            clean_binary_mtime = binary.stat().st_mtime_ns
            warm_document = compiled_version()
            self.assertFalse(warm_document["git_dirty"])
            self.assertNotEqual(
                binary.stat().st_mtime_ns,
                clean_binary_mtime,
                "checkout-derived identity must refresh on every warm Cargo invocation",
            )

            # An untracked path changes no pre-existing file or Git metadata.
            # The always-rerun sentinel must still make its creation/removal
            # visible to the complete Git dirty query.
            (root / "untracked-source.txt").write_text("untracked\n", encoding="utf-8")
            self.assertTrue(compiled_version()["git_dirty"])
            (root / "untracked-source.txt").unlink()
            self.assertFalse(compiled_version()["git_dirty"])

            # Preserve the original mtime after changing tracked content. A
            # finite Cargo path inventory is mtime-based and can miss this;
            # checkout-derived identity must not.
            clean_stat = tracked_source.stat()
            tracked_source.write_text("dirty\n", encoding="utf-8")
            os.utime(
                tracked_source,
                ns=(clean_stat.st_atime_ns, clean_stat.st_mtime_ns),
            )
            self.assertEqual(tracked_source.stat().st_mtime_ns, clean_stat.st_mtime_ns)
            document = compiled_version()
            self.assertEqual(document["git_sha"], expected_sha)
            self.assertTrue(document["git_dirty"])
            self.assertTrue(document["build_version"].endswith(".dirty"))
            self.assertEqual(document["build_timestamp"], "1970-01-01T00:00:00Z")
            run("git", "restore", "tracked-source/input.txt", cwd=root)
            self.assertFalse(compiled_version()["git_dirty"])

            # chmod changes Git's executable bit without changing file mtime.
            tracked_source.chmod(0o755)
            self.assertIn("mode change", run("git", "diff", "--summary", cwd=root).stdout)
            self.assertTrue(compiled_version()["git_dirty"])
            run("git", "restore", "tracked-source/input.txt", cwd=root)
            self.assertFalse(compiled_version()["git_dirty"])

            # Removing the directory invalidates both the file and its former
            # parent, then restoring the complete subtree must become clean.
            shutil.rmtree(root / "tracked-source")
            self.assertTrue(compiled_version()["git_dirty"])
            run("git", "restore", "tracked-source", cwd=root)
            self.assertFalse(compiled_version()["git_dirty"])

            # Both commits have the same tree. Moving only the packed symbolic
            # branch ref must still update the embedded SHA.
            run(
                "git",
                "update-ref",
                symbolic_ref,
                base_sha,
                expected_sha,
                cwd=root,
            )
            self.assertEqual(
                run(
                    "git",
                    "status",
                    "--porcelain",
                    "--untracked-files=normal",
                    cwd=root,
                ).stdout,
                "",
            )
            moved_ref_document = compiled_version()
            self.assertEqual(moved_ref_document["git_sha"], base_sha)
            self.assertFalse(moved_ref_document["git_dirty"])

            # A partial override still reads one identity field from Git, so
            # both the SHA-only and dirty-only cases retain the sentinel.
            sha_only_environment = {
                **build_environment,
                "ENGRAM_BUILD_GIT_SHA": "c" * 40,
            }
            self.assertEqual(compiled_version(sha_only_environment)["git_sha"], "c" * 40)
            sha_only_mtime = binary.stat().st_mtime_ns
            compiled_version(sha_only_environment)
            self.assertNotEqual(binary.stat().st_mtime_ns, sha_only_mtime)

            dirty_only_environment = {
                **build_environment,
                "ENGRAM_BUILD_GIT_DIRTY": "0",
            }
            self.assertEqual(compiled_version(dirty_only_environment)["git_sha"], base_sha)
            dirty_only_mtime = binary.stat().st_mtime_ns
            compiled_version(dirty_only_environment)
            self.assertNotEqual(binary.stat().st_mtime_ns, dirty_only_mtime)

            # When both validated overrides own identity, the missing sentinel
            # is omitted and a second identical invocation must remain fresh.
            override_sha = "b" * 40
            override_environment = {
                **build_environment,
                "ENGRAM_BUILD_GIT_SHA": override_sha,
                "ENGRAM_BUILD_GIT_DIRTY": "0",
                "SOURCE_DATE_EPOCH": "1",
            }
            override_document = compiled_version(override_environment)
            self.assertEqual(override_document["git_sha"], override_sha)
            override_binary_mtime = binary.stat().st_mtime_ns
            self.assertEqual(compiled_version(override_environment), override_document)
            self.assertEqual(
                binary.stat().st_mtime_ns,
                override_binary_mtime,
                "fully overridden identity must not force a warm rebuild",
            )

            invalid_override_environment = {
                **override_environment,
                "ENGRAM_BUILD_GIT_SHA": "not-a-sha",
            }
            invalid_override = run(
                "cargo",
                "check",
                "--quiet",
                "--offline",
                "--locked",
                "-p",
                "engram-version",
                cwd=root,
                environment=invalid_override_environment,
                check=False,
            )
            self.assertNotEqual(invalid_override.returncode, 0)
            self.assertIn("Git SHA must be 40 or 64", invalid_override.stderr)

            # Release builders commonly consume a source archive without a
            # .git directory. Validated overrides must keep that build exact
            # instead of silently emitting an unknown identity.
            (root / ".git").unlink()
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
