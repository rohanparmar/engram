#!/usr/bin/env python3
"""Negative controls for secret, license, and scanner-lock policy."""

from __future__ import annotations

import argparse
import copy
import hashlib
import io
import importlib.util
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
LICENSE_SPEC = importlib.util.spec_from_file_location(
    "check_dependency_licenses", ROOT / "scripts/check_dependency_licenses.py"
)
assert LICENSE_SPEC is not None and LICENSE_SPEC.loader is not None
LICENSE_CHECKER = importlib.util.module_from_spec(LICENSE_SPEC)
sys.modules[LICENSE_SPEC.name] = LICENSE_CHECKER
LICENSE_SPEC.loader.exec_module(LICENSE_CHECKER)


class CiSecuritySelfTest(unittest.TestCase):
    @staticmethod
    def write_go_provenance_archive(
        source_root: Path, source_archive: Path, archive_root: str
    ) -> str:
        with tarfile.open(source_archive, "w:gz") as archive:
            archive.add(source_root, arcname=archive_root)
        return hashlib.sha256(source_archive.read_bytes()).hexdigest()

    @staticmethod
    def write_hostile_go_provenance_archive(
        source_archive: Path,
        members: list[tuple[str, bytes | None, bytes]],
    ) -> str:
        with tarfile.open(source_archive, "w:gz") as archive:
            for name, payload, member_type in members:
                member = tarfile.TarInfo(name)
                member.type = member_type
                if payload is None:
                    archive.addfile(member)
                else:
                    member.size = len(payload)
                    archive.addfile(member, io.BytesIO(payload))
        return hashlib.sha256(source_archive.read_bytes()).hexdigest()

    def make_go_provenance_fixture(
        self,
    ) -> tuple[Path, Path, Path, dict[str, object], dict[str, str]]:
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        fixture_root = Path(temporary.name)
        source_root = fixture_root / "source"
        source_root.mkdir()
        source_files = {
            "go.mod": (
                "module github.com/nats-io/nats-server/v2\n\ngo 1.26.0\n"
                "require github.com/nats-io/nats.go v1.51.0\n"
            ),
            "go.sum": (
                "github.com/nats-io/nats.go v1.51.0 "
                "h1:p2zFsAzvhIpFya8AIOHIbWf7NGvO34QpLGclyf7nXj8=\n"
                "github.com/nats-io/nats.go v1.51.0/go.mod "
                "h1:FQyySiasQQM8735Ddel3MRojmy4dA1IqCeyJ5jmPMbI=\n"
            ),
            "LICENSE": "root license\n",
            "main.go": "package main\n",
        }
        for relative, content in source_files.items():
            (source_root / relative).write_text(content, encoding="utf-8")
        embedded_license = source_root / "internal/fixture/LICENSE"
        embedded_license.parent.mkdir(parents=True)
        embedded_license.write_text("embedded license\n", encoding="utf-8")
        source_archive = fixture_root / "source.tar.gz"
        revision = "d3bc0453384d00d37991b084263e59af828fa90d"
        archive_root = f"nats-server-{revision}"
        archive_sha256 = self.write_go_provenance_archive(source_root, source_archive, archive_root)

        fake_bin = fixture_root / "bin"
        fake_bin.mkdir()
        fake_go = fake_bin / "go"
        fake_go.write_text(
            f"""#!{sys.executable}
import json
import os
from pathlib import Path
import sys

arguments = sys.argv[1:]
cache = Path(os.environ["GOMODCACHE"])
download = cache / "cache/download/github.com/nats-io/nats.go/@v"
module = cache / "github.com/nats-io/nats.go@v1.51.0"
download.mkdir(parents=True, exist_ok=True)
module.mkdir(parents=True, exist_ok=True)
info = download / "v1.51.0.info"
go_mod = download / "v1.51.0.mod"
zip_path = download / "v1.51.0.zip"
info.write_text("v1.51.0\\n", encoding="utf-8")
go_mod.write_text("module github.com/nats-io/nats.go\\n", encoding="utf-8")
zip_path.write_bytes(b"fixture zip\\n")
(module / "LICENSE").write_text("dependency license\\n", encoding="utf-8")

dependency = {{
    "Path": "github.com/nats-io/nats.go",
    "Version": "v1.51.0",
    "Info": str(info),
    "GoMod": str(go_mod),
    "Zip": str(zip_path),
    "Dir": str(module),
    "Sum": "h1:p2zFsAzvhIpFya8AIOHIbWf7NGvO34QpLGclyf7nXj8=",
    "GoModSum": "h1:FQyySiasQQM8735Ddel3MRojmy4dA1IqCeyJ5jmPMbI=",
}}
if arguments == ["version"]:
    print("go version go1.26.7 fixture/arm64")
elif arguments == ["mod", "download", "-json"]:
    print(json.dumps(dependency))
elif arguments == ["mod", "verify"]:
    print("all modules verified")
elif arguments == ["list", "-m", "-json", "all"]:
    print(json.dumps({{
        "Path": "github.com/nats-io/nats-server/v2",
        "Main": True,
        "Dir": str(Path.cwd()),
        "GoMod": str(Path.cwd() / "go.mod"),
    }}))
    print(json.dumps(dependency))
elif arguments == ["mod", "graph"]:
    print("github.com/nats-io/nats-server/v2 github.com/nats-io/nats.go@v1.51.0")
elif arguments and arguments[0] == "build":
    if (
        arguments[1:4] != ["-buildvcs=false", "-trimpath", "-ldflags"]
        or arguments[-1] != "."
        or "-o" not in arguments
        or os.environ.get("CGO_ENABLED") != "0"
    ):
        print("unexpected build contract", file=sys.stderr)
        raise SystemExit(2)
    output = Path(arguments[arguments.index("-o") + 1])
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_text(
        "#!{sys.executable}\\n"
        "import sys\\n"
        "if sys.argv[1:] == ['--version']:\\n"
        "    print('nats-server: v2.14.5')\\n"
        "else:\\n"
        "    raise SystemExit(2)\\n",
        encoding="utf-8",
    )
    output.chmod(0o755)
elif len(arguments) == 3 and arguments[:2] == ["version", "-m"]:
    print(f"{{arguments[2]}}: go1.26.7")
    print("\\tpath\\tgithub.com/nats-io/nats-server/v2")
else:
    print("unexpected fake Go invocation: " + " ".join(arguments), file=sys.stderr)
    raise SystemExit(2)
""",
            encoding="utf-8",
        )
        fake_go.chmod(0o755)

        manifest: dict[str, object] = {
            "schema_version": 1,
            "task_id": "M0-011",
            "artifact": "fixture",
            "ecosystem": "go",
            "scope": "fixture source graph",
            "source": {
                "repository": "https://github.com/nats-io/nats-server",
                "revision": revision,
                "archive_url": f"https://codeload.github.com/nats-io/nats-server/tar.gz/{revision}",
                "archive_root": archive_root,
                "archive_sha256": archive_sha256,
                "builder_image": "docker.io/library/golang:1.26.7-alpine3.24@sha256:"
                "28d89ee9cc0ff9fec75c82ca201e6bf7fdf9a679d4b7b24dfa04f2bb766bb468",
                "go_version": "go1.26.7",
                "proxy": "https://proxy.golang.org",
                "sumdb": "sum.golang.org",
                "files": {
                    "go.mod": hashlib.sha256((source_root / "go.mod").read_bytes()).hexdigest(),
                    "go.sum": hashlib.sha256((source_root / "go.sum").read_bytes()).hexdigest(),
                },
            },
            "build": {
                "package": ".",
                "cgo_enabled": False,
                "ldflags": (
                    "-s -w -X github.com/nats-io/nats-server/v2/server.gitCommit="
                    f"{revision} -X github.com/nats-io/nats-server/v2/server.serverVersion=v2.14.5"
                ),
                "version_arguments": ["--version"],
                "expected_version": "nats-server: v2.14.5",
            },
            "repository_inputs": {
                "deploy/compose/nats/Dockerfile": (
                    "e3a080233657cbf38b2f0024aca9f0d40517ccd70f6871e4cf714f0493cec909"
                )
            },
            "license_policy": {
                "path": "config/license-policy.json",
                "sha256": "8909c75b1d682d57eb0b9f51992a73b7c6ad96bf1b6a26d384c1ef963a334e0a",
                "evaluation": "pass",
                "legal_approval": "not_claimed",
                "publication_clearance": "not_claimed",
            },
            "root_module": {
                "path": "github.com/nats-io/nats-server/v2",
                "version": "v2.14.5",
                "source_repository": "https://github.com/nats-io/nats-server",
                "declared_license_expression": "Apache-2.0",
                "license_files": [
                    {
                        "path": "LICENSE",
                        "sha256": "308161daebbe9e38c1774e1e59f16f970629eb690ad8d139d19a0756e077a046",
                        "spdx_expression": "Apache-2.0",
                    },
                    {
                        "path": "internal/fixture/LICENSE",
                        "sha256": "c7c3bd224794bab5ed19ff07164acdd6997b6a888dcc5d13679ff877f518c7eb",
                        "spdx_expression": "BSD-3-Clause",
                    },
                ],
            },
            "graph": {
                "resolved_module_count": 2,
                "downloaded_module_count": 2,
                "edge_count": 1,
                "sha256": hashlib.sha256(
                    b"github.com/nats-io/nats-server/v2 github.com/nats-io/nats.go@v1.51.0\n"
                ).hexdigest(),
            },
            "modules": [
                {
                    "path": "github.com/nats-io/nats.go",
                    "version": "v1.51.0",
                    "sum": "h1:p2zFsAzvhIpFya8AIOHIbWf7NGvO34QpLGclyf7nXj8=",
                    "go_mod_sum": "h1:FQyySiasQQM8735Ddel3MRojmy4dA1IqCeyJ5jmPMbI=",
                    "info_sha256": hashlib.sha256(b"v1.51.0\n").hexdigest(),
                    "go_mod_sha256": hashlib.sha256(
                        b"module github.com/nats-io/nats.go\n"
                    ).hexdigest(),
                    "zip_sha256": "d67e1b270e95f221db91ada9dc505641cbf690fc5a6001ec64df5137319a0504",
                    "source_repository": "https://github.com/nats-io/nats.go",
                    "declared_license_expression": "MIT",
                    "license_files": [
                        {
                            "path": "LICENSE",
                            "sha256": "b2907c12df63d8f25db0c10bf660f03a004055b4940fdd2db519461d6ed9de0f",
                            "spdx_expression": "MIT",
                        }
                    ],
                }
            ],
            "limitations": ["fixture does not claim legal approval"],
        }
        manifest_path = fixture_root / "manifest.json"
        environment = os.environ.copy()
        environment["PATH"] = f"{fake_bin}{os.pathsep}{environment.get('PATH', '')}"
        return manifest_path, source_root, source_archive, manifest, environment

    def run_go_provenance_fixture(
        self,
        manifest_path: Path,
        source_root: Path,
        source_archive: Path,
        manifest: dict[str, object],
        environment: dict[str, str],
    ) -> subprocess.CompletedProcess[str]:
        manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
        environment["ENGRAM_GO_PROVENANCE_TEST_LOCAL_RUNNER"] = "1"
        return subprocess.run(
            [
                sys.executable,
                str(ROOT / "scripts/verify_go_module_provenance.py"),
                "--manifest",
                str(manifest_path),
                "--source-archive",
                str(source_archive),
                "--test-local-runner",
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
            env=environment,
        )

    def test_go_provenance_source_replay_is_checksum_bound(self) -> None:
        manifest_path, source_root, source_archive, manifest, environment = (
            self.make_go_provenance_fixture()
        )
        completed = self.run_go_provenance_fixture(
            manifest_path, source_root, source_archive, manifest, environment
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)

        hostile_manifests: list[tuple[str, dict[str, object], str]] = []
        changed_sum = copy.deepcopy(manifest)
        changed_sum["modules"][0]["sum"] = "h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="
        hostile_manifests.append(("module sum", changed_sum, "module evidence differs"))
        missing_license = copy.deepcopy(manifest)
        missing_license["root_module"]["license_files"].pop()
        hostile_manifests.append(
            ("root embedded license", missing_license, "root license evidence differs")
        )
        changed_graph = copy.deepcopy(manifest)
        changed_graph["graph"]["sha256"] = "0" * 64
        hostile_manifests.append(("graph", changed_graph, "module graph differs"))
        changed_build_version = copy.deepcopy(manifest)
        changed_build_version["build"]["expected_version"] = "nats-server: v9.9.9"
        hostile_manifests.append(
            ("built binary version", changed_build_version, "binary version differs")
        )

        for label, hostile_manifest, diagnostic in hostile_manifests:
            with self.subTest(label=label):
                rejected = self.run_go_provenance_fixture(
                    manifest_path,
                    source_root,
                    source_archive,
                    hostile_manifest,
                    environment,
                )
                self.assertNotEqual(rejected.returncode, 0)
                self.assertIn(diagnostic, rejected.stderr)

        original_go_sum = (source_root / "go.sum").read_text(encoding="utf-8")
        (source_root / "go.sum").write_text(original_go_sum + "drift\n", encoding="utf-8")
        manifest["source"]["archive_sha256"] = self.write_go_provenance_archive(
            source_root, source_archive, str(manifest["source"]["archive_root"])
        )
        rejected_source = self.run_go_provenance_fixture(
            manifest_path, source_root, source_archive, manifest, environment
        )
        self.assertNotEqual(rejected_source.returncode, 0)
        self.assertIn("source file hash differs", rejected_source.stderr)

    def test_go_provenance_replays_only_the_authenticated_archive(self) -> None:
        manifest_path, source_root, source_archive, manifest, environment = (
            self.make_go_provenance_fixture()
        )
        (source_root / "evil.go").write_text("package main\n", encoding="utf-8")

        completed = self.run_go_provenance_fixture(
            manifest_path, source_root, source_archive, manifest, environment
        )

        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertIn("TEST-ONLY non-authoritative local replay", completed.stdout)

    def test_go_provenance_rejects_unlisted_licence_evidence(self) -> None:
        manifest_path, source_root, source_archive, manifest, environment = (
            self.make_go_provenance_fixture()
        )
        (source_root / "LICENCE.third-party").write_text(
            "unlisted license evidence\n", encoding="utf-8"
        )
        manifest["source"]["archive_sha256"] = self.write_go_provenance_archive(
            source_root, source_archive, str(manifest["source"]["archive_root"])
        )

        rejected = self.run_go_provenance_fixture(
            manifest_path, source_root, source_archive, manifest, environment
        )

        self.assertNotEqual(rejected.returncode, 0)
        self.assertIn("root license evidence differs", rejected.stderr)

    def test_go_provenance_rejects_unlisted_copyright_evidence(self) -> None:
        manifest_path, source_root, source_archive, manifest, environment = (
            self.make_go_provenance_fixture()
        )
        (source_root / "COPYRIGHT").write_text(
            "unlisted copyright and license evidence\n", encoding="utf-8"
        )
        manifest["source"]["archive_sha256"] = self.write_go_provenance_archive(
            source_root, source_archive, str(manifest["source"]["archive_root"])
        )

        rejected = self.run_go_provenance_fixture(
            manifest_path, source_root, source_archive, manifest, environment
        )

        self.assertNotEqual(rejected.returncode, 0)
        self.assertIn("root license evidence differs", rejected.stderr)

    def test_go_provenance_rejects_symlink_license_evidence(self) -> None:
        manifest_path, source_root, source_archive, manifest, environment = (
            self.make_go_provenance_fixture()
        )
        linked_license = source_root / "linked/LICENSE"
        linked_license.parent.mkdir()
        linked_license.symlink_to(source_archive)
        manifest["root_module"]["license_files"].append(
            {
                "path": "linked/LICENSE",
                "sha256": "371e16ce98051a3ea7af3eaef8b87d69033154fb5bb33da349d611f0fae061d6",
                "spdx_expression": "MIT",
            }
        )
        manifest["source"]["archive_sha256"] = self.write_go_provenance_archive(
            source_root, source_archive, str(manifest["source"]["archive_root"])
        )

        rejected = self.run_go_provenance_fixture(
            manifest_path, source_root, source_archive, manifest, environment
        )

        self.assertNotEqual(rejected.returncode, 0)
        self.assertIn("link or special member", rejected.stderr)

    def test_go_provenance_rejects_hostile_archive_members(self) -> None:
        manifest_path, source_root, source_archive, manifest, environment = (
            self.make_go_provenance_fixture()
        )
        archive_root = str(manifest["source"]["archive_root"])
        hostile_cases = (
            (
                "traversal",
                [
                    (archive_root, None, tarfile.DIRTYPE),
                    (f"{archive_root}/../escape", b"escape\n", tarfile.REGTYPE),
                ],
                "unsafe path",
            ),
            (
                "duplicate",
                [
                    (archive_root, None, tarfile.DIRTYPE),
                    (f"{archive_root}/go.mod", b"first\n", tarfile.REGTYPE),
                    (f"{archive_root}/go.mod", b"second\n", tarfile.REGTYPE),
                ],
                "duplicate member",
            ),
            (
                "special",
                [
                    (archive_root, None, tarfile.DIRTYPE),
                    (f"{archive_root}/named-pipe", None, tarfile.FIFOTYPE),
                ],
                "link or special member",
            ),
        )

        for label, members, diagnostic in hostile_cases:
            with self.subTest(label=label):
                manifest["source"]["archive_sha256"] = self.write_hostile_go_provenance_archive(
                    source_archive, members
                )
                rejected = self.run_go_provenance_fixture(
                    manifest_path, source_root, source_archive, manifest, environment
                )
                self.assertNotEqual(rejected.returncode, 0)
                self.assertIn(diagnostic, rejected.stderr)

    def test_committed_nats_go_provenance_manifest_is_valid(self) -> None:
        completed = subprocess.run(
            [
                sys.executable,
                str(ROOT / "scripts/verify_go_module_provenance.py"),
                "--manifest",
                "config/go-module-provenance/nats.json",
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )

        self.assertEqual(completed.returncode, 0, completed.stderr)
        self.assertIn("Go module provenance manifest passed", completed.stdout)

    def test_go_provenance_rejects_boolean_license_policy_schema(self) -> None:
        committed = json.loads(
            (ROOT / "config/go-module-provenance/nats.json").read_text(encoding="utf-8")
        )
        with tempfile.TemporaryDirectory() as temporary:
            fixture_root = Path(temporary)
            (fixture_root / "scripts").mkdir()
            (fixture_root / "config").mkdir()
            dockerfile = fixture_root / "deploy/compose/nats/Dockerfile"
            dockerfile.parent.mkdir(parents=True)
            shutil.copy2(ROOT / "scripts/verify_go_module_provenance.py", fixture_root / "scripts")
            shutil.copy2(ROOT / "scripts/check_dependency_licenses.py", fixture_root / "scripts")
            shutil.copy2(ROOT / "deploy/compose/nats/Dockerfile", dockerfile)
            policy = json.loads((ROOT / "config/license-policy.json").read_text(encoding="utf-8"))
            policy["schema_version"] = True
            policy_path = fixture_root / "config/license-policy.json"
            policy_path.write_text(json.dumps(policy), encoding="utf-8")
            committed["license_policy"]["sha256"] = hashlib.sha256(
                policy_path.read_bytes()
            ).hexdigest()
            manifest_path = fixture_root / "manifest.json"
            manifest_path.write_text(json.dumps(committed), encoding="utf-8")

            completed = subprocess.run(
                [
                    sys.executable,
                    str(fixture_root / "scripts/verify_go_module_provenance.py"),
                    "--manifest",
                    str(manifest_path),
                ],
                cwd=fixture_root,
                check=False,
                capture_output=True,
                text=True,
            )

        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("license policy schema_version must equal integer 1", completed.stderr)

    def test_go_provenance_local_runner_is_not_a_public_authoritative_mode(self) -> None:
        manifest_path, _, source_archive, manifest, environment = self.make_go_provenance_fixture()
        manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
        completed = subprocess.run(
            [
                sys.executable,
                str(ROOT / "scripts/verify_go_module_provenance.py"),
                "--manifest",
                str(manifest_path),
                "--source-archive",
                str(source_archive),
                "--test-local-runner",
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
            env=environment,
        )

        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("test-only and non-authoritative", completed.stderr)

    def test_go_provenance_rejects_a_remote_docker_endpoint(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            source_archive = Path(temporary) / "source.tar.gz"
            source_archive.write_bytes(b"not reached\n")
            environment = os.environ.copy()
            environment["DOCKER_HOST"] = "tcp://example.invalid:2376"
            completed = subprocess.run(
                [
                    sys.executable,
                    str(ROOT / "scripts/verify_go_module_provenance.py"),
                    "--manifest",
                    "config/go-module-provenance/nats.json",
                    "--source-archive",
                    str(source_archive),
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
                env=environment,
            )

        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("DOCKER_HOST must use an absolute local Unix socket", completed.stderr)

    def test_go_provenance_static_contract_fails_closed(self) -> None:
        committed = json.loads(
            (ROOT / "config/go-module-provenance/nats.json").read_text(encoding="utf-8")
        )
        hostile_cases: list[tuple[str, dict[str, object], str]] = []
        denied_license = copy.deepcopy(committed)
        denied_license["modules"][0]["declared_license_expression"] = "AGPL-3.0-only"
        hostile_cases.append(
            ("denied license", denied_license, "license policy rejected source evidence")
        )
        drifted_input = copy.deepcopy(committed)
        drifted_input["repository_inputs"]["deploy/compose/nats/Dockerfile"] = "0" * 64
        hostile_cases.append(("repository input", drifted_input, "repository input hash differs"))
        repointed_policy = copy.deepcopy(committed)
        repointed_policy["license_policy"]["path"] = "config/ci-source-gaps.json"
        hostile_cases.append(
            ("repointed policy", repointed_policy, "must name the canonical repository policy")
        )
        invented_repository = copy.deepcopy(committed)
        invented_repository["modules"][0]["source_repository"] = "https://example.com/clean"
        hostile_cases.append(
            (
                "invented module repository",
                invented_repository,
                "source_repository differs from its module path",
            )
        )
        drifted_builder = copy.deepcopy(committed)
        drifted_builder["source"]["builder_image"] = (
            "docker.io/library/golang:1.26.7-alpine3.24@sha256:" + "0" * 64
        )
        hostile_cases.append(
            ("drifted builder", drifted_builder, "Dockerfile differs from the manifest")
        )
        drifted_build_identity = copy.deepcopy(committed)
        drifted_build_identity["build"]["expected_version"] = "nats-server: v9.9.9"
        hostile_cases.append(
            (
                "drifted build identity",
                drifted_build_identity,
                "build version and ldflags must bind",
            )
        )
        drifted_proxy = copy.deepcopy(committed)
        drifted_proxy["source"]["proxy"] = "https://attacker.invalid,https://proxy.golang.org"
        hostile_cases.append(("fallback Go proxy", drifted_proxy, "source.proxy must equal"))
        boolean_schema = copy.deepcopy(committed)
        boolean_schema["schema_version"] = True
        hostile_cases.append(
            ("boolean schema version", boolean_schema, "schema_version must equal integer 1")
        )
        boolean_graph_count = copy.deepcopy(committed)
        boolean_graph_count["graph"]["edge_count"] = True
        hostile_cases.append(
            (
                "boolean graph count",
                boolean_graph_count,
                "graph.edge_count must be a positive integer",
            )
        )
        boolean_download_count = copy.deepcopy(committed)
        boolean_download_count["graph"]["downloaded_module_count"] = True
        hostile_cases.append(
            (
                "boolean downloaded count",
                boolean_download_count,
                "graph.downloaded_module_count must be a positive integer",
            )
        )
        boolean_resolved_count = copy.deepcopy(committed)
        boolean_resolved_count["graph"]["resolved_module_count"] = True
        hostile_cases.append(
            (
                "boolean resolved count",
                boolean_resolved_count,
                "graph.resolved_module_count must be a positive integer",
            )
        )
        empty_module_closure = copy.deepcopy(committed)
        empty_module_closure["modules"] = []
        empty_module_closure["graph"]["downloaded_module_count"] = True
        empty_module_closure["graph"]["resolved_module_count"] = True
        empty_module_closure["graph"]["edge_count"] = True
        hostile_cases.append(
            ("empty boolean module closure", empty_module_closure, "modules must not be empty")
        )

        for label, manifest, diagnostic in hostile_cases:
            with self.subTest(label=label), tempfile.TemporaryDirectory() as temporary:
                manifest_path = Path(temporary) / "manifest.json"
                manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
                completed = subprocess.run(
                    [
                        sys.executable,
                        str(ROOT / "scripts/verify_go_module_provenance.py"),
                        "--manifest",
                        str(manifest_path),
                    ],
                    cwd=ROOT,
                    check=False,
                    capture_output=True,
                    text=True,
                )
                self.assertNotEqual(completed.returncode, 0)
                self.assertIn(diagnostic, completed.stderr)

    def test_hub_fuzz_workspace_mirrors_root_rust_lints(self) -> None:
        root_manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
        fuzz_manifest = tomllib.loads(
            (ROOT / "services/hub/fuzz/Cargo.toml").read_text(encoding="utf-8")
        )

        self.assertTrue(fuzz_manifest["lints"]["workspace"])
        self.assertEqual(
            fuzz_manifest["workspace"]["lints"],
            root_manifest["workspace"]["lints"],
        )

    def test_cargo_inventory_covers_nested_manifests_without_duplicates(self) -> None:
        shared = {
            "name": "shared",
            "version": "1.0.0",
            "license": "MIT",
        }
        nested = {
            "name": "nested-only",
            "version": "2.0.0",
            "license": "Apache-2.0",
        }
        metadata = [
            {"packages": [shared]},
            {"packages": [shared, nested]},
        ]

        with mock.patch.object(LICENSE_CHECKER, "run_json", side_effect=metadata) as run:
            inventory = LICENSE_CHECKER.cargo_inventory(ROOT)

        self.assertEqual(
            inventory,
            [
                {
                    "ecosystem": "cargo",
                    "name": "nested-only",
                    "version": "2.0.0",
                    "license": "Apache-2.0",
                },
                {
                    "ecosystem": "cargo",
                    "name": "shared",
                    "version": "1.0.0",
                    "license": "MIT",
                },
            ],
        )
        self.assertEqual(run.call_count, len(LICENSE_CHECKER.CARGO_MANIFESTS))
        for call, manifest in zip(run.call_args_list, LICENSE_CHECKER.CARGO_MANIFESTS):
            self.assertIn(str(manifest), call.args[0])

    def make_repository(self) -> Path:
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        subprocess.run(["git", "init", "-q", "-b", "main"], cwd=root, check=True)
        subprocess.run(
            ["git", "config", "user.email", "security-fixture@example.invalid"],
            cwd=root,
            check=True,
        )
        subprocess.run(["git", "config", "user.name", "Security fixture"], cwd=root, check=True)
        return root

    def commit(self, root: Path, message: str) -> str:
        subprocess.run(["git", "add", "-A"], cwd=root, check=True)
        subprocess.run(["git", "commit", "-qm", message], cwd=root, check=True)
        return subprocess.run(
            ["git", "rev-parse", "HEAD"],
            cwd=root,
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()

    def run_secret_scan(self, root: Path, base: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [
                os.environ.get("PYTHON", "python3"),
                str(ROOT / "scripts/check_secrets.py"),
                "--root",
                str(root),
                "--base-ref",
                base,
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )

    def run_license_expression(self, expression: str) -> subprocess.CompletedProcess[str]:
        with tempfile.TemporaryDirectory() as temporary:
            inventory = Path(temporary) / "inventory.json"
            inventory.write_text(
                json.dumps(
                    [
                        {
                            "ecosystem": "fixture",
                            "name": "spdx-expression",
                            "version": "1",
                            "license": expression,
                        }
                    ]
                ),
                encoding="utf-8",
            )
            return subprocess.run(
                [
                    "python3",
                    "scripts/check_dependency_licenses.py",
                    "--inventory-file",
                    str(inventory),
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )

    def test_disallowed_license_fails_for_the_intended_reason(self) -> None:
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

    def test_empty_dependency_inventory_fails_closed(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            inventory = Path(temporary) / "inventory.json"
            inventory.write_text("[]\n", encoding="utf-8")
            completed = subprocess.run(
                [
                    "python3",
                    "scripts/check_dependency_licenses.py",
                    "--inventory-file",
                    str(inventory),
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("dependency inventory is empty", completed.stderr)

    def test_spdx_or_accepts_a_selectable_permissive_branch(self) -> None:
        completed = self.run_license_expression("MIT OR Apache-2.0 OR LGPL-2.1-or-later")
        self.assertEqual(completed.returncode, 0, completed.stderr)

    def test_spdx_and_requires_every_license_obligation(self) -> None:
        completed = self.run_license_expression("MIT AND LGPL-2.1-or-later")
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("denied license token LGPL-2.1-or-later", completed.stderr)

    def test_spdx_parentheses_and_operator_precedence_fail_closed(self) -> None:
        selectable = self.run_license_expression("MIT OR Apache-2.0 AND LGPL-2.1-or-later")
        self.assertEqual(selectable.returncode, 0, selectable.stderr)

        mandatory_denied = self.run_license_expression("(MIT OR Apache-2.0) AND LGPL-2.1-or-later")
        self.assertNotEqual(mandatory_denied.returncode, 0)
        self.assertIn("denied license token LGPL-2.1-or-later", mandatory_denied.stderr)

    def test_malformed_spdx_expressions_fail_closed(self) -> None:
        malformed = ("OR", "WITH", "MIT OR", "MIT??", "(MIT OR)")
        with tempfile.TemporaryDirectory() as temporary:
            inventory = Path(temporary) / "inventory.json"
            for expression in malformed:
                with self.subTest(expression=expression):
                    inventory.write_text(
                        json.dumps(
                            [
                                {
                                    "ecosystem": "fixture",
                                    "name": "malformed",
                                    "version": "1",
                                    "license": expression,
                                }
                            ]
                        ),
                        encoding="utf-8",
                    )
                    completed = subprocess.run(
                        [
                            "python3",
                            "scripts/check_dependency_licenses.py",
                            "--inventory-file",
                            str(inventory),
                        ],
                        cwd=ROOT,
                        check=False,
                        capture_output=True,
                        text=True,
                    )
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn("invalid SPDX expression", completed.stderr)

    def test_high_confidence_secret_is_redacted_and_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Path(temporary) / "secret.txt"
            fixture.write_text("token=" + "ghp_" + "A" * 40 + "\n", encoding="utf-8")
            report = Path(temporary) / "report.json"
            completed = subprocess.run(
                [
                    "python3",
                    "scripts/check_secrets.py",
                    "--output",
                    str(report),
                    str(fixture),
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("github-token", completed.stderr)
            self.assertNotIn("ghp_", completed.stderr)
            payload = json.loads(report.read_text(encoding="utf-8"))
            self.assertEqual(payload["finding_count"], 1)
            self.assertTrue(payload["findings"][0]["redacted"])

    def test_modern_github_pat_is_redacted_and_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            fixture = Path(temporary) / "secret.txt"
            fixture.write_text("github_pat_" + "A" * 82 + "\n", encoding="utf-8")
            completed = subprocess.run(
                ["python3", "scripts/check_secrets.py", str(fixture)],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("github-fine-grained-pat", completed.stderr)
            self.assertNotIn("github_pat_", completed.stderr)

    def test_public_interoperability_key_is_not_misclassified(self) -> None:
        completed = subprocess.run(
            [
                "python3",
                "scripts/check_secrets.py",
                "tests/fixtures/golden_event.public-test-key.json",
            ],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
        )
        self.assertEqual(completed.returncode, 0, completed.stderr)

    def test_transient_secret_in_intermediate_commit_is_rejected(self) -> None:
        root = self.make_repository()
        (root / "history.txt").write_text("clean\n", encoding="utf-8")
        base = self.commit(root, "base")
        (root / "history.txt").write_text("token=" + "ghp_" + "T" * 40 + "\n", encoding="utf-8")
        self.commit(root, "introduce transient secret")
        (root / "history.txt").write_text("clean again\n", encoding="utf-8")
        self.commit(root, "delete transient secret")

        completed = self.run_secret_scan(root, base)
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("contribution:", completed.stderr)
        self.assertIn("github-token", completed.stderr)
        self.assertNotIn("ghp_", completed.stderr)

    def test_secret_in_commit_message_is_rejected(self) -> None:
        root = self.make_repository()
        (root / "history.txt").write_text("clean\n", encoding="utf-8")
        base = self.commit(root, "base")
        (root / "history.txt").write_text("still clean\n", encoding="utf-8")
        self.commit(root, "message leak " + "ghp_" + "M" * 40)

        completed = self.run_secret_scan(root, base)
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("contribution-message:", completed.stderr)
        self.assertIn("github-token", completed.stderr)
        self.assertNotIn("ghp_", completed.stderr)

    def test_deletion_only_secret_remediation_is_not_blocked(self) -> None:
        root = self.make_repository()
        (root / "history.txt").write_text("token=" + "ghp_" + "R" * 40 + "\n", encoding="utf-8")
        base = self.commit(root, "base with historical secret")
        (root / "history.txt").write_text("redacted\n", encoding="utf-8")
        self.commit(root, "remove historical secret")

        completed = self.run_secret_scan(root, base)
        self.assertEqual(completed.returncode, 0, completed.stderr)

    def test_osv_assets_are_full_platform_locked(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            lock = tomllib.load(handle)
        scanner = lock["security"]["osv_scanner"]
        self.assertEqual(scanner["version"], "2.3.8")
        self.assertEqual(
            set(scanner["assets"]),
            {"darwin_amd64", "darwin_arm64", "linux_amd64", "linux_arm64"},
        )
        for asset in scanner["assets"].values():
            self.assertRegex(asset["sha256"], r"^[0-9a-f]{64}$")
            self.assertGreater(asset["bytes"], 1_000_000)

    def test_corrupt_cached_osv_binary_fails_before_execution(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            scanner = tomllib.load(handle)["security"]["osv_scanner"]
        platform_key = {
            ("Darwin", "x86_64"): "darwin_amd64",
            ("Darwin", "arm64"): "darwin_arm64",
            ("Linux", "x86_64"): "linux_amd64",
            ("Linux", "aarch64"): "linux_arm64",
            ("Linux", "arm64"): "linux_arm64",
        }[(platform.system(), platform.machine())]
        with tempfile.TemporaryDirectory() as temporary:
            cache = Path(temporary)
            binary = cache / f"v{scanner['version']}" / scanner["assets"][platform_key]["name"]
            binary.parent.mkdir(parents=True)
            binary.write_text("#!/bin/sh\necho should-not-run\n", encoding="utf-8")
            binary.chmod(0o755)
            environment = os.environ.copy()
            environment.update(
                {
                    "ENGRAM_OSV_NO_DOWNLOAD": "1",
                    "ENGRAM_SECURITY_TOOL_CACHE_DIR": str(cache),
                }
            )
            completed = subprocess.run(
                [str(ROOT / "scripts/osv-scanner.sh"), "--print-path"],
                cwd=ROOT,
                env=environment,
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("OSV-Scanner size mismatch", completed.stderr)
        self.assertNotIn("should-not-run", completed.stdout + completed.stderr)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--quiet", action="store_true")
    arguments = parser.parse_args()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(CiSecuritySelfTest)
    result = unittest.TextTestRunner(verbosity=1 if arguments.quiet else 2).run(suite)
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
