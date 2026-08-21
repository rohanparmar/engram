#!/usr/bin/env python3
"""Static and hostile checks for the M0-011 security baseline."""

from __future__ import annotations

from contextlib import redirect_stderr
import copy
import hashlib
import io
import json
import os
from datetime import datetime, timedelta, timezone
from pathlib import Path, PurePosixPath
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

import verify_container_runtime  # noqa: E402
from versions_lock import VersionsLockError, load_versions_lock  # noqa: E402


PLATFORMS = {"darwin_amd64", "darwin_arm64", "linux_amd64", "linux_arm64"}
TEST_IMAGE_ID = "sha256:" + "a" * 64
TEST_ARTIFACT_NAME = TEST_IMAGE_ID
TEST_IMAGE_REFERENCE = "engram-security-test:local"
TEST_EXTERNAL_DIGEST = "sha256:" + "9" * 64
TEST_EXTERNAL_REFERENCE = f"docker.io/library/engram-security-test:1.0@{TEST_EXTERNAL_DIGEST}"
TEST_EXTERNAL_REPO_DIGEST = f"engram-security-test@{TEST_EXTERNAL_DIGEST}"
TEST_REPORT_ID = "019fcfc4-69a7-7318-9196-4995748389f9"
TEST_REPORT_IDS = {
    "inventory": "019fcfc4-69a7-7318-9196-4995748389f9",
    "actionable": "019fcfc4-69a8-7318-9196-4995748389f9",
    "secrets": "019fcfc4-69a9-7318-9196-4995748389f9",
    "vex": "019fcfc4-69aa-7318-9196-4995748389f9",
}
TEST_CREATED_AT = "2026-08-05T08:03:03.655204+05:30"
TEST_DIFF_ID = "sha256:" + "b" * 64


def complete_image_metadata(
    image_id: str = TEST_IMAGE_ID,
    reference: str = TEST_IMAGE_REFERENCE,
    diff_ids: list[str] | None = None,
    *,
    include_layer_digests: bool = True,
    repo_tags: list[str] | None = None,
    repo_digests: list[str] | None = None,
) -> dict:
    layer_diff_ids = [TEST_DIFF_ID] if diff_ids is None else diff_ids
    layers = [
        {
            **({"Digest": "sha256:" + "c" * 64} if include_layer_digests else {}),
            "DiffID": diff_id,
            "Size": 512,
        }
        for diff_id in layer_diff_ids
    ]
    return {
        "ImageID": image_id,
        "Reference": reference,
        "Size": 1024,
        "ImageConfig": {
            "architecture": "arm64",
            "config": {},
            "os": "linux",
            "rootfs": {"type": "layers", "diff_ids": layer_diff_ids},
        },
        "DiffIDs": layer_diff_ids,
        "Layers": layers,
        "RepoTags": [TEST_IMAGE_REFERENCE] if repo_tags is None else repo_tags,
        "RepoDigests": ([TEST_EXTERNAL_REPO_DIGEST] if repo_digests is None else repo_digests),
    }


def docker_inspect_payload(
    *,
    image_id: str = TEST_IMAGE_ID,
    diff_ids: list[str] | None = None,
    repo_tags: list[str] | None = None,
    repo_digests: list[str] | None = None,
) -> list[dict]:
    return [
        {
            "Id": image_id,
            "RepoTags": [TEST_IMAGE_REFERENCE] if repo_tags is None else repo_tags,
            "RepoDigests": ([TEST_EXTERNAL_REPO_DIGEST] if repo_digests is None else repo_digests),
            "RootFS": {
                "Type": "layers",
                "Layers": [TEST_DIFF_ID] if diff_ids is None else diff_ids,
            },
        }
    ]


def cyclonedx_sbom(
    *,
    image_id: str = TEST_IMAGE_ID,
    artifact_name: str = TEST_ARTIFACT_NAME,
    image_reference: str = TEST_IMAGE_REFERENCE,
    trivy_version: str,
    components: list[dict] | None = None,
    diff_ids: list[str] | None = None,
    repo_tags: list[str] | None = None,
    repo_digests: list[str] | None = None,
) -> dict:
    image_metadata = complete_image_metadata(
        image_id,
        image_reference,
        diff_ids,
        repo_tags=repo_tags,
        repo_digests=repo_digests,
    )
    component_inventory = [] if components is None else components
    component_refs = [component["bom-ref"] for component in component_inventory]
    root_properties = [
        {
            "name": "aquasecurity:trivy:DiffID",
            "value": diff_id,
        }
        for diff_id in sorted(image_metadata["DiffIDs"])
    ]
    root_properties.extend(
        [
            {"name": "aquasecurity:trivy:ImageID", "value": image_id},
            {"name": "aquasecurity:trivy:Reference", "value": image_reference},
            *(
                {"name": "aquasecurity:trivy:RepoDigest", "value": value}
                for value in sorted(image_metadata["RepoDigests"])
            ),
            *(
                {"name": "aquasecurity:trivy:RepoTag", "value": value}
                for value in sorted(image_metadata["RepoTags"])
            ),
            {"name": "aquasecurity:trivy:SchemaVersion", "value": "2"},
            {"name": "aquasecurity:trivy:Size", "value": str(image_metadata["Size"])},
        ]
    )
    if image_metadata["RepoDigests"]:
        primary_digest = image_metadata["RepoDigests"][0].split("@", maxsplit=1)[1]
        root_reference = f"pkg:oci/test@{primary_digest}"
        root_component = {
            "bom-ref": root_reference,
            "type": "container",
            "name": artifact_name,
            "purl": root_reference,
            "properties": root_properties,
        }
    else:
        root_reference = "4d843a3d-382f-4ff0-a376-23f0c4fcb69c"
        root_component = {
            "bom-ref": root_reference,
            "type": "container",
            "name": artifact_name,
            "properties": root_properties,
        }
    return {
        "$schema": "http://cyclonedx.org/schema/bom-1.6.schema.json",
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "serialNumber": "urn:uuid:79c76f03-9bed-4e34-a8e4-ab50acbe13a9",
        "version": 1,
        "metadata": {
            "timestamp": TEST_CREATED_AT,
            "component": root_component,
            "tools": {
                "components": [
                    {
                        "type": "application",
                        "manufacturer": {"name": "Aqua Security Software Ltd."},
                        "group": "aquasecurity",
                        "name": "trivy",
                        "version": trivy_version,
                    }
                ]
            },
        },
        "components": component_inventory,
        "dependencies": [
            {"ref": root_reference, "dependsOn": component_refs},
            *({"ref": reference, "dependsOn": []} for reference in component_refs),
        ],
        "vulnerabilities": [],
    }


def trivy_command(script: str, output_name: str) -> str:
    output = f'--output "$container_report_dir/{output_name}"'
    output_offset = script.index(output)
    start = max(
        script.rfind("  run_tool trivy image \\\n", 0, output_offset),
        script.rfind("  run_tool trivy config \\\n", 0, output_offset),
        script.rfind("  if ! run_tool trivy image \\\n", 0, output_offset),
        script.rfind("    if ! run_tool trivy config \\\n", 0, output_offset),
        script.rfind("    run_tool trivy image \\\n", 0, output_offset),
        script.rfind("    run_tool trivy config \\\n", 0, output_offset),
    )
    if start < 0:
        raise ValueError(f"no Trivy command produces {output_name}")
    end_candidates = [
        offset
        for marker in (
            "\n  run_tool trivy ",
            "\n    run_tool trivy ",
            "\n  if ",
            "\n    if ",
            "\n  fi",
            "\n    fi",
            "\n  python3 scripts/verify_container_scan_reports.py",
        )
        if (offset := script.find(marker, output_offset)) >= 0
    ]
    if not end_candidates:
        raise ValueError(f"Trivy command for {output_name} has no bounded end")
    end = min(end_candidates)
    return script[start:end]


def trivy_image_command(script: str, output_name: str) -> str:
    command = trivy_command(script, output_name)
    if not command.startswith(("  run_tool trivy image \\\n", "  if ! run_tool trivy image \\\n")):
        raise ValueError(f"Trivy command for {output_name} is not an image scan")
    if '    "$image_id"' not in command:
        raise ValueError(f"Trivy image command for {output_name} has no immutable image-ID target")
    if '    "$image"' in command or '    "$image_reference"' in command:
        raise ValueError(f"Trivy image command for {output_name} targets a mutable reference")
    return command


def container_scan_contract_failures(script: str) -> list[str]:
    failures: list[str] = []
    try:
        inventory = trivy_image_command(script, "$slug-vulnerability-inventory.json")
        actionable = trivy_image_command(script, "$slug-actionable-vulnerabilities.json")
        secrets = trivy_image_command(script, "$slug-secret-findings.json")
        vex_adjudicated = trivy_image_command(script, "$slug-vex-adjudicated-vulnerabilities.json")
    except ValueError as error:
        return [str(error)]

    for output_name in (
        "$slug-vulnerability-inventory.json",
        "$slug-actionable-vulnerabilities.json",
        "$slug-vex-adjudicated-vulnerabilities.json",
        "$slug-secret-findings.json",
        "$slug-misconfigurations.json",
        "$slug-image.cdx.json",
    ):
        try:
            command = (
                trivy_command(script, output_name)
                if output_name == "$slug-misconfigurations.json"
                else trivy_image_command(script, output_name)
            )
        except ValueError as error:
            failures.append(str(error))
            continue
        if command.count("--config /dev/null") != 1:
            failures.append(f"Trivy command for {output_name} does not neutralize cwd config")
        if output_name != "$slug-misconfigurations.json" and "--image-src docker" not in command:
            failures.append(f"Trivy image command for {output_name} may use a remote source")
    try:
        misconfigurations = trivy_command(script, "$slug-misconfigurations.json")
    except ValueError as error:
        failures.append(str(error))
    else:
        if '"$dockerfile"' not in misconfigurations:
            failures.append("misconfiguration command does not target the exact Dockerfile")
    if '--expected-dockerfile "$dockerfile"' not in script:
        failures.append("misconfiguration verifier is not bound to the exact Dockerfile")

    for required in (
        "--scanners vuln",
        "--severity HIGH,CRITICAL",
        "--ignore-unfixed",
        "--exit-code 0",
        '"$@"',
    ):
        if required not in actionable:
            failures.append(f"actionable vulnerability command lacks {required}")
    if "--scanners vuln,secret" in actionable:
        failures.append("actionable vulnerability command also scans secrets")
    if "--vex" in actionable or "--show-suppressed" in actionable:
        failures.append("raw actionable vulnerability command applies VEX")
    for label, command in (
        ("inventory", inventory),
        ("actionable", actionable),
        ("VEX-adjudicated", vex_adjudicated),
    ):
        if "--list-all-pkgs" not in command:
            failures.append(f"{label} vulnerability command omits the complete package inventory")

    for required in (
        "--scanners vuln",
        "--severity HIGH,CRITICAL",
        "--ignore-unfixed",
        "--vex config/grafana-tempo.openvex.json",
        "--show-suppressed",
        "--exit-code 0",
    ):
        if required not in vex_adjudicated:
            failures.append(f"VEX-adjudicated vulnerability command lacks {required}")
    if "--ignore-status" in vex_adjudicated:
        failures.append("VEX-adjudicated vulnerability command overrides ignore-unfixed")

    for required in (
        "--scanners secret",
        "--severity UNKNOWN,LOW,MEDIUM,HIGH,CRITICAL",
        "--config /dev/null",
        "--secret-config config/trivy-secret.yaml",
        "--exit-code 0",
        "--format json",
    ):
        if required not in secrets:
            failures.append(f"all-severity secret command lacks {required}")
    if secrets.count("--severity ") != 1:
        failures.append("all-severity secret command does not have exactly one severity flag")
    for forbidden in (
        "--severity HIGH,CRITICAL",
        "--ignore-unfixed",
        '"$@"',
        "--skip-files",
    ):
        if forbidden in secrets:
            failures.append(f"all-severity secret command contains forbidden {forbidden}")
    return failures


def run_container_report_verifier(
    paths: dict[str, Path],
    *,
    image_source: str = "repository-build",
    include_misconfigurations: bool = True,
    expected_dockerfile: str = "Dockerfile",
    include_image_inspect: bool = True,
    expected_image_reference: str | None = None,
    image_id: str = "nats",
    policy_path: Path | None = None,
    vex_document_path: Path | None = None,
    vex_adjudicated_path: Path | None = None,
) -> subprocess.CompletedProcess[str]:
    if expected_image_reference is None:
        expected_image_reference = (
            TEST_EXTERNAL_REFERENCE if image_source == "external" else TEST_IMAGE_REFERENCE
        )
    command = [
        "python3",
        "scripts/verify_container_scan_reports.py",
        "--inventory",
        str(paths["inventory"]),
        "--actionable-vulnerabilities",
        str(paths["actionable"]),
        "--secrets",
        str(paths["secrets"]),
        "--sbom",
        str(paths["sbom"]),
        "--image-source",
        image_source,
        "--image-id",
        image_id,
        "--expected-image-reference",
        expected_image_reference,
    ]
    if policy_path is not None:
        command.extend(("--policy", str(policy_path)))
    if vex_document_path is not None:
        command.extend(("--vex-document", str(vex_document_path)))
    if vex_adjudicated_path is not None:
        command.extend(("--vex-adjudicated-vulnerabilities", str(vex_adjudicated_path)))
    if include_image_inspect:
        command.extend(("--image-inspect", str(paths["inspect"])))
    if include_misconfigurations:
        command.extend(
            (
                "--misconfigurations",
                str(paths["misconfigurations"]),
                "--expected-dockerfile",
                expected_dockerfile,
            )
        )
    return subprocess.run(
        command,
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
    )


class SecurityBaselineSelfTest(unittest.TestCase):
    def test_security_tools_have_four_platform_archive_locks(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            security = tomllib.load(handle)["security"]
        policy = json.loads((ROOT / "config/license-policy.json").read_text())
        allowed_licenses = set(policy["allowed_spdx_identifiers"])

        self.assertEqual(security["osv_scanner"]["license"], "Apache-2.0")
        self.assertEqual(security["cargo_deny"]["version"], "0.20.2")
        self.assertEqual(security["trivy"]["version"], "0.70.0")
        self.assertTrue(security["trivy"]["release_immutable"])
        self.assertNotIn(
            security["trivy"]["version"],
            {"0.69.4", "0.69.5", "0.69.6"},
        )
        for tool_name in ("cargo_deny", "trivy"):
            tool = security[tool_name]
            for token in tool["license"].replace(" OR ", " ").split():
                self.assertIn(token, allowed_licenses)
            self.assertEqual(set(tool["assets"]), PLATFORMS)
            for asset in tool["assets"].values():
                self.assertNotIn("/", asset["name"])
                self.assertNotIn("..", asset["name"])
                self.assertRegex(asset["sha256"], r"^[0-9a-f]{64}$")
                self.assertGreater(asset["bytes"], 1_000_000)
                self.assertFalse(asset["member"].startswith("/"))
                self.assertNotIn("../", asset["member"])

    def test_cargo_policy_matches_dependency_allowlist_and_denies_unknown_sources(self) -> None:
        with (ROOT / "deny.toml").open("rb") as handle:
            deny = tomllib.load(handle)
        policy = json.loads((ROOT / "config/license-policy.json").read_text())

        self.assertEqual(set(deny["licenses"]["allow"]), set(policy["allowed_spdx_identifiers"]))
        self.assertEqual(deny["bans"]["wildcards"], "deny")
        self.assertEqual(deny["advisories"]["ignore"], [])
        self.assertEqual(deny["licenses"]["exceptions"], [])
        self.assertEqual(deny["bans"]["allow"], [])
        self.assertEqual(deny["bans"]["deny"], [])
        self.assertEqual(deny["bans"]["skip"], [])
        self.assertEqual(deny["bans"]["skip-tree"], [])
        self.assertEqual(deny["sources"]["unknown-registry"], "deny")
        self.assertEqual(deny["sources"]["unknown-git"], "deny")
        self.assertEqual(deny["sources"]["allow-git"], [])
        self.assertEqual(
            deny["sources"]["allow-registry"],
            ["https://github.com/rust-lang/crates.io-index"],
        )
        self.assertEqual(
            deny["sources"]["allow-org"],
            {"github": [], "gitlab": [], "bitbucket": []},
        )

    def test_model_and_plugin_artifacts_are_unsupported_by_default(self) -> None:
        policy = json.loads((ROOT / "config/license-policy.json").read_text())
        artifact = policy["artifact_intake"]
        self.assertEqual(artifact["model_weights"]["default"], "unsupported")
        self.assertEqual(artifact["model_weights"]["approved_licenses"], [])
        self.assertEqual(artifact["plugins"]["default"], "unsupported")
        self.assertTrue(artifact["plugins"]["source_license_review_allowlist"])
        for class_name in ("model_weights", "plugins"):
            self.assertTrue(artifact[class_name]["unsupported_conditions"])
            self.assertTrue(artifact[class_name]["activation_requirements"])

    def test_trivy_has_no_active_suppression(self) -> None:
        lines = (ROOT / ".trivyignore").read_text().splitlines()
        active = [
            line.strip() for line in lines if line.strip() and not line.lstrip().startswith("#")
        ]
        self.assertEqual(active, [])
        self.assertNotIn("*", "\n".join(active))

        policy = json.loads((ROOT / "config/container-vulnerability-policy.json").read_text())
        self.assertEqual(policy["schema_version"], 3)
        self.assertTrue(policy["fail_when_vendor_fix_is_available"])
        self.assertEqual(policy["unfixed_behavior"], "report-and-track")
        self.assertTrue(policy["secret_findings_fail"])
        self.assertEqual(policy["secret_severity_scope"], "all")
        self.assertTrue(policy["high_or_critical_misconfigurations_fail"])
        self.assertTrue(policy["inline_ignore_comments_forbidden"])
        inventory = {entry["id"]: entry for entry in policy["image_inventory"]}
        self.assertEqual(
            list(inventory),
            [
                "database",
                "migrator",
                "otel",
                "nats",
                "busybox",
                "minio",
                "temporal-admin-tools",
                "temporal-server",
                "prometheus",
                "grafana",
            ],
        )
        self.assertEqual(
            {
                image_id: (entry["source"], entry["services"])
                for image_id, entry in inventory.items()
            },
            {
                "database": ("repository-build", ["database"]),
                "migrator": ("repository-build", ["database-migrate"]),
                "otel": ("repository-build", ["otel-collector"]),
                "nats": ("repository-build", ["nats"]),
                "busybox": (
                    "external",
                    [
                        "engram-hub",
                        "engram-inspector",
                        "engram-model-gateway",
                        "engram-temporal-worker",
                        "minio-volume-init",
                        "nats-volume-init",
                    ],
                ),
                "minio": ("external", ["minio"]),
                "temporal-admin-tools": (
                    "repository-build",
                    ["temporal-admin", "temporal-schema"],
                ),
                "temporal-server": ("repository-build", ["temporal"]),
                "prometheus": ("external", ["prometheus"]),
                "grafana": ("repository-build", ["grafana"]),
            },
        )
        self.assertEqual(
            {
                image_id: (
                    entry["compose_reference"],
                    entry["dockerfile"],
                    entry["build_context"],
                )
                for image_id, entry in inventory.items()
                if entry["source"] == "repository-build"
            },
            {
                "database": (
                    "engram-db:m0-008-local",
                    "db/container/Dockerfile",
                    "db/container",
                ),
                "migrator": (
                    "engram-db-migrator:m0-008-local",
                    "deploy/compose/migrator/Dockerfile",
                    ".",
                ),
                "otel": (
                    "engram-otel-collector:m0-011-local",
                    "deploy/compose/otel/Dockerfile",
                    "deploy/compose/otel",
                ),
                "nats": (
                    "engram-nats:m0-011-local",
                    "deploy/compose/nats/Dockerfile",
                    "deploy/compose/nats",
                ),
                "grafana": (
                    "engram-grafana:m0-011-local",
                    "deploy/compose/grafana/Dockerfile",
                    "deploy/compose/grafana",
                ),
                "temporal-admin-tools": (
                    "engram-temporal-admin-tools:m0-011-local",
                    "deploy/compose/temporal/admin-tools.Dockerfile",
                    "deploy/compose/temporal",
                ),
                "temporal-server": (
                    "engram-temporal-server:m0-011-local",
                    "deploy/compose/temporal/server.Dockerfile",
                    "deploy/compose/temporal",
                ),
            },
        )
        for entry in inventory.values():
            if entry["source"] == "external":
                self.assertEqual(entry["compose_source_reference"], entry["compose_reference"])
        self.assertEqual(
            policy["layer_only_exclusions"],
            [
                {
                    "image_ids": ["database", "migrator"],
                    "path": "usr/local/bin/gosu",
                    "reason": (
                        "Trivy 0.70 reports the base-layer Go binary after the database "
                        "and migrator images replace that path with the tracked setpriv "
                        "shell wrapper."
                    ),
                    "required_runtime_proof": "scripts/verify_container_runtime.py",
                }
            ],
        )
        security_script = (ROOT / "scripts/security.sh").read_text()
        self.assertEqual(security_script.count("--skip-files usr/local/bin/gosu"), 2)
        self.assertEqual(security_script.count('set -- "$@" --skip-files usr/local/bin/gosu'), 2)
        self.assertEqual(
            security_script.count('[ "$profile" = "database" ] || [ "$profile" = "migrator" ]'),
            2,
        )
        self.assertIn('verify_container_runtime.py --image "$image_id" --profile', security_script)
        self.assertEqual(security_script.count("python3 tests/temporal_archive_guard.py"), 1)
        self.assertIn('docker build --load --pull --platform "$platform"', security_script)
        self.assertIn('--iidfile "$image_id_file"', security_script)
        self.assertIn('docker pull --platform "$platform" "$reference"', security_script)
        self.assertEqual(security_script.count("docker image inspect"), 1)
        self.assertIn('inspect_target="$image_id"', security_script)
        self.assertIn('inspect_target="$image"', security_script)
        self.assertIn('"$inspect_target" > "$image_inspect"', security_script)
        self.assertIn('$slug-image-inspect.json"', security_script)
        self.assertIn('--image-inspect "$image_inspect"', security_script)
        self.assertIn('--emit-inspect-image-id \\\n        < "$image_inspect"', security_script)
        self.assertIn('--verify-inspect "$image" \\\n        < "$image_inspect"', security_script)
        self.assertNotIn("--format '{{.Id}}'", security_script)
        self.assertIn('"RepoTags":{{json .RepoTags}}', security_script)
        self.assertIn('"RepoDigests":{{json .RepoDigests}}', security_script)
        self.assertIn('--expected-image-reference "$image_reference"', security_script)
        self.assertNotIn("--expected-artifact-name", security_script)
        container_runner = security_script.split("run_container() {", 1)[1].split(
            '\n}\n\ncase "$mode"', 1
        )[0]
        build_offset = container_runner.index("build_security_image \\\n")
        archive_guard_offset = container_runner.index("python3 tests/temporal_archive_guard.py")
        iid_read_offset = container_runner.index('image_id="$(<"$image_id_file")"')
        inspect_target_offset = container_runner.index('inspect_target="$image_id"')
        inspect_offset = container_runner.index("docker image inspect \\\n")
        scan_offset = container_runner.index("scan_security_image \\\n")
        self.assertLess(archive_guard_offset, build_offset)
        self.assertLess(build_offset, iid_read_offset)
        self.assertLess(iid_read_offset, inspect_target_offset)
        self.assertLess(inspect_target_offset, inspect_offset)
        self.assertLess(inspect_offset, scan_offset)
        self.assertIn(
            'inventory="$(python3 scripts/verify_container_image_inventory.py --emit-tsv)"',
            security_script,
        )
        self.assertNotIn("--compose", security_script)
        self.assertIn(
            'container_report_dir="$(mktemp -d "$report_dir/container-run.XXXXXX")"',
            security_script,
        )
        self.assertNotIn("--builder", security_script)
        secret_config = [
            line.strip()
            for line in (ROOT / "config/trivy-secret.yaml").read_text().splitlines()
            if line.strip() and not line.lstrip().startswith("#")
        ]
        self.assertEqual(
            secret_config,
            ["rules: []", "allow-rules: []", "disable-rules: []"],
        )
        workflow = (ROOT / ".github/workflows/security.yml").read_text()
        self.assertNotIn(".cache/trivy", workflow)

    def test_temporal_runtime_matches_the_pinned_upstream_base_contract(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            versions = tomllib.load(handle)
        runtime = versions["temporal"]["runtime_packages"]
        base = versions["containers"]["alpine_3_23_5"]["reference"]
        expected_packages = (
            f"ca-certificates={runtime['ca_certificates']} "
            f"tzdata={runtime['tzdata']} zlib={runtime['zlib']}"
        )
        for name in ("server.Dockerfile", "admin-tools.Dockerfile"):
            source = (ROOT / "deploy/compose/temporal" / name).read_text()
            flattened = " ".join(source.replace("\\\n", " ").split())
            self.assertEqual(source.count(f"FROM {base}"), 1)
            self.assertNotIn("FROM docker.io/temporalio/", source)
            self.assertIn(f"apk add --no-cache {expected_packages}", flattened)

    def test_otel_runtime_lock_hashes_fail_closed_without_traceback(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            versions = tomllib.load(handle)
        fields = (
            "version",
            "engram_config_sha256",
            "collector_source_license_sha256",
            "contrib_source_license_sha256",
            "contrib_source_notice_sha256",
        )
        lock_text = (ROOT / "versions.lock").read_text()

        def run_candidate(candidate: str | bytes) -> tuple[int, str]:
            with tempfile.TemporaryDirectory(prefix="engram-otel-runtime-lock-") as temporary:
                fixture_root = Path(temporary)
                fixture_otel = fixture_root / "deploy/compose/otel"
                fixture_otel.mkdir(parents=True)
                shutil.copy2(ROOT / "deploy/compose/otel/collector.yaml", fixture_otel)
                if isinstance(candidate, bytes):
                    (fixture_root / "versions.lock").write_bytes(candidate)
                else:
                    (fixture_root / "versions.lock").write_text(candidate)
                stderr = io.StringIO()
                with (
                    patch.object(verify_container_runtime, "ROOT", fixture_root),
                    patch.object(
                        verify_container_runtime.sys,
                        "argv",
                        [
                            "verify_container_runtime.py",
                            "--image",
                            "engram-otel-collector:test",
                            "--profile",
                            "otel",
                        ],
                    ),
                    patch.object(
                        verify_container_runtime.subprocess,
                        "run",
                        return_value=subprocess.CompletedProcess(
                            ["docker", "image", "inspect"], 0, "10001:10001\n", ""
                        ),
                    ),
                    patch.object(
                        verify_container_runtime,
                        "docker_run",
                        side_effect=AssertionError("runtime asset probe ran with an invalid lock"),
                    ),
                    redirect_stderr(stderr),
                ):
                    result = verify_container_runtime.main()
                return result, stderr.getvalue()

        for field in fields:
            needle = f'{field} = "{versions["otel"][field]}"\n'
            result, diagnostic = run_candidate(lock_text.replace(needle, "", 1))
            self.assertEqual(result, 1)
            self.assertIn(f"missing {field}", diagnostic)
            self.assertNotIn("Traceback", diagnostic)

        for field in fields:
            needle = f'{field} = "{versions["otel"][field]}"\n'
            result, diagnostic = run_candidate(
                lock_text.replace(needle, f'{field} = "not-a-sha"\n', 1)
            )
            self.assertEqual(result, 1)
            self.assertIn(f"malformed {field}", diagnostic)
            self.assertNotIn("Traceback", diagnostic)

        for label, candidate, expected in (
            (
                "missing table",
                lock_text.replace("[otel]\n", "[removed_otel]\n", 1),
                "missing [otel]",
            ),
            (
                "scalar table",
                "otel = 7\n" + lock_text.replace("[otel]\n", "[removed_otel]\n", 1),
                "malformed [otel]",
            ),
        ):
            with self.subTest(otel_runtime_lock=label):
                result, diagnostic = run_candidate(candidate)
                self.assertEqual(result, 1)
                self.assertIn(expected, diagnostic)
                self.assertNotIn("Traceback", diagnostic)

        result, diagnostic = run_candidate(b"\xff\xfe\x00")
        self.assertEqual(result, 1)
        self.assertIn("versions.lock is unreadable", diagnostic)
        self.assertNotIn("Traceback", diagnostic)

    def test_shared_versions_lock_loader_rejects_hostile_root_tables(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-hostile-versions-lock-") as temporary:
            fixture = Path(temporary) / "versions.lock"
            for label, payload, expected in (
                ("missing", b"[otel]\nversion = '0.159.0'\n", "missing [containers]"),
                ("scalar", b"containers = 7\n", "malformed [containers]"),
                (
                    "scalar entry",
                    b"[containers]\notel_collector_contrib_0_159_0 = 7\n",
                    "malformed [containers.otel_collector_contrib_0_159_0]",
                ),
                (
                    "scalar platform digests",
                    b"[containers.otel_collector_contrib_0_159_0]\n"
                    b"reference = 'example.invalid/otel@sha256:0000'\n"
                    b"index_digest = '0000'\n"
                    b"platform_digests = 7\n",
                    "malformed [containers.otel_collector_contrib_0_159_0].platform_digests",
                ),
                (
                    "scalar platform digest value",
                    b"[containers.otel_collector_contrib_0_159_0]\n"
                    b"reference = 'example.invalid/otel@sha256:0000'\n"
                    b"index_digest = '0000'\n"
                    b"[containers.otel_collector_contrib_0_159_0.platform_digests]\n"
                    b"linux_amd64 = 7\n"
                    b"linux_arm64 = '0000000000000000000000000000000000000000000000000000000000000000'\n",
                    "malformed [containers.otel_collector_contrib_0_159_0].platform_digests values",
                ),
                (
                    "missing platform digest",
                    b"[containers.otel_collector_contrib_0_159_0]\n"
                    b"reference = 'example.invalid/otel@sha256:0000'\n"
                    b"index_digest = '0000'\n"
                    b"[containers.otel_collector_contrib_0_159_0.platform_digests]\n"
                    b"linux_arm64 = '0000000000000000000000000000000000000000000000000000000000000000'\n",
                    "malformed [containers.otel_collector_contrib_0_159_0].platform_digests values",
                ),
                ("non-UTF-8", b"\xff\xfe\x00", "versions.lock is unreadable"),
            ):
                with self.subTest(hostile_lock=label):
                    fixture.write_bytes(payload)
                    with self.assertRaisesRegex(VersionsLockError, re.escape(expected)):
                        load_versions_lock(
                            fixture,
                            required_tables=("containers",),
                            mapping_entry_tables=("containers",),
                            mapping_entry_string_fields=("reference", "index_digest"),
                            mapping_entry_platform_digest_fields=("platform_digests",),
                        )

        container_gate = (ROOT / "tests/container_digests.py").read_text()
        telemetry_gate = (ROOT / "tests/telemetry_contracts.py").read_text()
        self.assertIn("load_versions_lock(", container_gate)
        self.assertIn('"containers",', container_gate)
        self.assertIn("load_versions_lock(", telemetry_gate)
        self.assertIn(
            'mapping_entry_tables=("containers",)',
            telemetry_gate,
        )

    def test_osv_scans_bind_an_empty_repository_config(self) -> None:
        config = ROOT / "config/osv-scanner.toml"
        active_lines = [
            line.strip()
            for line in config.read_text().splitlines()
            if line.strip() and not line.lstrip().startswith("#")
        ]
        self.assertEqual(active_lines, [])
        wrapper = (ROOT / "scripts/osv-scanner.sh").read_text()
        self.assertIn(
            'set -- scan source --config "$repo_root/config/osv-scanner.toml" "${@:3}"',
            wrapper,
        )
        with tempfile.TemporaryDirectory(prefix="engram-osv-config-override-") as temporary:
            environment = os.environ.copy()
            environment.update(
                {
                    "ENGRAM_OSV_NO_DOWNLOAD": "1",
                    "ENGRAM_SECURITY_TOOL_CACHE_DIR": temporary,
                }
            )
            completed = subprocess.run(
                [
                    "bash",
                    "scripts/osv-scanner.sh",
                    "scan",
                    "source",
                    "--config",
                    "attacker/osv-scanner.toml",
                    "--lockfile",
                    "Cargo.lock",
                ],
                cwd=ROOT,
                env=environment,
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertEqual(completed.returncode, 2)
        self.assertIn("reject caller-supplied config overrides", completed.stderr)

    def test_container_secrets_are_a_separate_all_severity_gate(self) -> None:
        security_script = (ROOT / "scripts/security.sh").read_text()
        self.assertEqual(container_scan_contract_failures(security_script), [])
        self.assertIn("local -a failed_slugs=()", security_script)
        self.assertIn("if ! scan_security_image \\\n", security_script)
        self.assertIn("failed after complete inventory traversal", security_script)
        self.assertIn('--image-id "$slug"', security_script)
        self.assertIn("--policy config/container-vulnerability-policy.json", security_script)

        hostile_mutations = {
            "severity filter": security_script.replace(
                "    --severity UNKNOWN,LOW,MEDIUM,HIGH,CRITICAL \\\n",
                "    --severity HIGH,CRITICAL \\\n",
                1,
            ),
            "combined scanner": security_script.replace(
                "    --scanners secret \\\n", "    --scanners vuln,secret \\\n", 1
            ),
            "cwd config restored": security_script.replace("    --config /dev/null \\\n", "", 1),
            "vulnerability path exclusion": security_script.replace(
                "    --severity UNKNOWN,LOW,MEDIUM,HIGH,CRITICAL \\\n",
                '    --severity UNKNOWN,LOW,MEDIUM,HIGH,CRITICAL \\\n    "$@" \\\n',
                1,
            ),
            "package inventory disabled": security_script.replace(
                "    --list-all-pkgs \\\n", "", 1
            ),
            "Dockerfile verifier target removed": security_script.replace(
                '      --expected-dockerfile "$dockerfile"\n', "", 1
            ),
        }
        for label, mutated in hostile_mutations.items():
            with self.subTest(label=label):
                self.assertTrue(container_scan_contract_failures(mutated))

        for output_name in (
            "$slug-vulnerability-inventory.json",
            "$slug-actionable-vulnerabilities.json",
            "$slug-secret-findings.json",
            "$slug-image.cdx.json",
        ):
            with self.subTest(mutable_image_target=output_name):
                command = trivy_image_command(security_script, output_name)
                mutated = security_script.replace(
                    command,
                    command.replace('    "$image_id"', '    "$image_reference"', 1),
                    1,
                )
                self.assertTrue(container_scan_contract_failures(mutated))

    def test_repository_build_files_have_no_inline_scan_suppression(self) -> None:
        policy = json.loads((ROOT / "config/container-vulnerability-policy.json").read_text())
        repository_entries = [
            entry for entry in policy["image_inventory"] if entry["source"] == "repository-build"
        ]
        security_script = (ROOT / "scripts/security.sh").read_text()
        self.assertIn(
            '"$image" "$dockerfile" "$build_context" "$platform" "$image_id_file"',
            security_script,
        )
        self.assertIn(
            'verify_container_runtime.py --image "$image_id" --profile "$profile"',
            security_script,
        )
        for entry in repository_entries:
            with self.subTest(image=entry["id"]):
                dockerfile = (ROOT / entry["dockerfile"]).read_text()
                self.assertNotIn("trivy:ignore", dockerfile.lower())
                hostile = dockerfile + "\n# TrIvY:IgNoRe:AVD-DS-0002\n"
                self.assertIn("trivy:ignore", hostile.lower())

    def test_every_compose_image_is_in_the_deduplicated_scan_inventory(self) -> None:
        policy_path = ROOT / "config/container-vulnerability-policy.json"
        compose_path = ROOT / "deploy/compose/docker-compose.yml"
        policy = json.loads(policy_path.read_text())
        entries = policy["image_inventory"]
        external = [entry for entry in entries if entry["source"] == "external"]
        self.assertEqual(
            [entry["id"] for entry in external],
            [
                "busybox",
                "minio",
                "prometheus",
            ],
        )
        self.assertEqual(len(entries), 10)
        self.assertEqual(len({entry["compose_reference"] for entry in entries}), 10)
        self.assertEqual(sum(len(entry["services"]) for entry in entries), 16)
        self.assertEqual(
            {
                entry["id"]: entry["runtime_profile"]
                for entry in entries
                if entry["source"] == "repository-build"
            },
            {
                "database": "database",
                "migrator": "migrator",
                "otel": "otel",
                "nats": "nats",
                "grafana": "grafana",
                "temporal-admin-tools": "temporal-admin-tools",
                "temporal-server": "temporal-server",
            },
        )

        def verify(
            policy_candidate: Path,
            compose_candidate: Path,
            root_candidate: Path,
            *,
            environment: dict[str, str] | None = None,
        ) -> subprocess.CompletedProcess[str]:
            return subprocess.run(
                [
                    "python3",
                    "scripts/verify_container_image_inventory.py",
                    "--policy",
                    str(policy_candidate),
                    "--compose",
                    str(compose_candidate),
                    "--root",
                    str(root_candidate),
                ],
                cwd=ROOT,
                env=environment,
                check=False,
                capture_output=True,
                text=True,
            )

        self.assertEqual(verify(policy_path, compose_path, ROOT).returncode, 0)
        with tempfile.TemporaryDirectory(prefix="engram-image-inventory-") as temporary:
            fixture_root = Path(temporary) / "repository"
            shutil.copytree(ROOT / "deploy/compose", fixture_root / "deploy/compose")
            shutil.copytree(ROOT / "db/container", fixture_root / "db/container")
            fixture_policy = fixture_root / "policy.json"
            fixture_compose = fixture_root / "deploy/compose/docker-compose.yml"
            baseline_policy = policy_path.read_text()
            baseline_compose = compose_path.read_text()

            def reset_fixture() -> None:
                fixture_policy.write_text(baseline_policy)
                fixture_compose.write_text(baseline_compose)

            def verify_fixture() -> subprocess.CompletedProcess[str]:
                return verify(fixture_policy, fixture_compose, fixture_root)

            reset_fixture()
            schema_four = json.loads(baseline_policy)
            schema_four["schema_version"] = 4
            schema_four["local_development_risk_acceptance"] = {
                "id": "synthetic-inventory-acceptance",
                "owner": "synthetic-security-owner",
                "reviewer": "synthetic-security-reviewer",
                "approved_at": "2026-08-01T00:00:00Z",
                "expires_at": "2026-09-01T00:00:00Z",
                "scope": "local-development-only",
                "production_or_release_allowed": False,
                "compensating_controls": [
                    "Digest-bound images are reachable only through the local stack."
                ],
                "removal_condition": "Remove when fixed upstream images are digest-pinned.",
                "images": [
                    {
                        "id": "minio",
                        "source": "external",
                        "compose_reference": schema_four["image_inventory"][5]["compose_reference"],
                        "advisory_ids": ["CVE-2026-10001"],
                    }
                ],
            }
            fixture_policy.write_text(json.dumps(schema_four), encoding="utf-8")
            completed = verify_fixture()
            self.assertEqual(completed.returncode, 0, completed.stderr)

            reset_fixture()
            missing = baseline_compose + (
                "\nx-unreviewed:\n  image: docker.io/library/alpine:3.22@sha256:" + "1" * 64 + "\n"
            )
            fixture_compose.write_text(missing)
            completed = verify_fixture()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("missing_from_policy", completed.stderr)

            reset_fixture()
            drifted = json.loads(baseline_policy)
            drifted["image_inventory"][5]["compose_reference"] = drifted["image_inventory"][5][
                "compose_reference"
            ].replace("cf2364", "0f2364", 1)
            drifted["image_inventory"][5]["compose_source_reference"] = drifted["image_inventory"][
                5
            ]["compose_reference"]
            fixture_policy.write_text(json.dumps(drifted))
            completed = verify_fixture()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("inventory drift", completed.stderr.lower())

            reset_fixture()
            duplicated = json.loads(baseline_policy)
            duplicated["image_inventory"].append(dict(duplicated["image_inventory"][4]))
            duplicated["image_inventory"][-1]["id"] = "busybox-copy"
            fixture_policy.write_text(json.dumps(duplicated))
            completed = verify_fixture()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("duplicate reference", completed.stderr)

            reset_fixture()
            unpinned = json.loads(baseline_policy)
            old_reference = unpinned["image_inventory"][5]["compose_reference"]
            new_reference = old_reference.split("@", 1)[0]
            unpinned["image_inventory"][5]["compose_reference"] = new_reference
            unpinned["image_inventory"][5]["compose_source_reference"] = new_reference
            fixture_policy.write_text(json.dumps(unpinned))
            fixture_compose.write_text(baseline_compose.replace(old_reference, new_reference))
            completed = verify_fixture()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("not an exact Docker Hub tag and digest", completed.stderr)

            reset_fixture()
            malformed_tag = json.loads(baseline_policy)
            old_reference = malformed_tag["image_inventory"][5]["compose_reference"]
            new_reference = old_reference.replace(":RELEASE.2025-10-15T17-29-55Z@", ":bad/tag@")
            malformed_tag["image_inventory"][5]["compose_reference"] = new_reference
            malformed_tag["image_inventory"][5]["compose_source_reference"] = new_reference
            fixture_policy.write_text(json.dumps(malformed_tag))
            fixture_compose.write_text(baseline_compose.replace(old_reference, new_reference))
            completed = verify_fixture()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("not an exact Docker Hub tag and digest", completed.stderr)

            reset_fixture()
            otel_dockerfile = fixture_root / "deploy/compose/otel/Dockerfile"
            shutil.copyfile(otel_dockerfile, otel_dockerfile.with_name("Containerfile"))
            fixture_compose.write_text(
                baseline_compose.replace(
                    "      context: ./otel\n      dockerfile: Dockerfile\n",
                    "      context: ./otel\n      dockerfile: Containerfile\n",
                    1,
                )
            )
            completed = verify_fixture()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("Dockerfile mismatch", completed.stderr)

            reset_fixture()
            fixture_compose.write_text(
                baseline_compose.replace(
                    "      context: ./otel\n", "      context: ../../db/container\n", 1
                )
            )
            completed = verify_fixture()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("build context mismatch", completed.stderr)

            reset_fixture()
            fixture_compose.write_text(
                baseline_compose.replace(
                    "      dockerfile: Dockerfile\n      pull: false\n",
                    "      dockerfile: Dockerfile\n      target: hostile-stage\n      pull: false\n",
                    1,
                )
            )
            completed = verify_fixture()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("unsupported build fields", completed.stderr)

            for field, value, expected in (
                ("build_context", "db/container", "build context mismatch"),
                ("dockerfile", "db/container/Dockerfile", "Dockerfile mismatch"),
            ):
                with self.subTest(policy_build_field=field):
                    reset_fixture()
                    mismatched = json.loads(baseline_policy)
                    mismatched["image_inventory"][2][field] = value
                    fixture_policy.write_text(json.dumps(mismatched))
                    completed = verify_fixture()
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn(expected, completed.stderr)

            for first, second in ((0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)):
                with self.subTest(runtime_profile_swap=(first, second)):
                    reset_fixture()
                    swapped = json.loads(baseline_policy)
                    first_profile = swapped["image_inventory"][first]["runtime_profile"]
                    swapped["image_inventory"][first]["runtime_profile"] = swapped[
                        "image_inventory"
                    ][second]["runtime_profile"]
                    swapped["image_inventory"][second]["runtime_profile"] = first_profile
                    fixture_policy.write_text(json.dumps(swapped))
                    completed = verify_fixture()
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn("runtime profile must be", completed.stderr)

            reset_fixture()
            renamed_swap = json.loads(baseline_policy)
            for field in ("id", "runtime_profile"):
                (
                    renamed_swap["image_inventory"][0][field],
                    renamed_swap["image_inventory"][1][field],
                ) = (
                    renamed_swap["image_inventory"][1][field],
                    renamed_swap["image_inventory"][0][field],
                )
            fixture_policy.write_text(json.dumps(renamed_swap))
            completed = verify_fixture()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("runtime profile must be", completed.stderr)

            reset_fixture()
            minio_reference = policy["image_inventory"][5]["compose_reference"]
            fixture_compose.write_text(
                baseline_compose.replace(
                    f"  minio:\n    image: {minio_reference}\n",
                    f"  minio:\n    image: {minio_reference}\n"
                    "    build:\n      context: ./otel\n      dockerfile: Dockerfile\n",
                    1,
                )
            )
            completed = verify_fixture()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("classification mismatch", completed.stderr)

            reset_fixture()
            fixture_compose.write_text(
                baseline_compose.replace(
                    "    build:\n      context: ./nats\n      dockerfile: Dockerfile\n",
                    "",
                    1,
                )
            )
            completed = verify_fixture()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("classification mismatch", completed.stderr)

            reset_fixture()
            busybox_reference = policy["image_inventory"][4]["compose_reference"]
            fixture_compose.write_text(
                baseline_compose.replace(
                    "\nnetworks:\n",
                    f"\n  hostile-busybox-copy:\n    image: {busybox_reference}\n"
                    "    profiles: [hostile]\n\nnetworks:\n",
                    1,
                )
            )
            completed = verify_fixture()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("service reuse mismatch", completed.stderr)

            for variable, value in {
                "COMPOSE_ENV_FILES": "/tmp/hostile.env",
                "COMPOSE_FILE": "/tmp/hostile-compose.yml",
                "COMPOSE_PROFILES": "hostile",
                "COMPOSE_PROJECT_NAME": "hostile-project",
                "ENGRAM_OTEL_IMAGE": "attacker/stale:latest",
                "ENGRAM_RENAMED_IMAGE": "attacker/stale:latest",
            }.items():
                with self.subTest(render_override=variable):
                    environment = os.environ.copy()
                    environment[variable] = value
                    completed = verify(
                        policy_path,
                        compose_path,
                        ROOT,
                        environment=environment,
                    )
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn("ambient Compose", completed.stderr)

            reset_fixture()
            fixture_compose.write_text(
                baseline_compose.replace("ENGRAM_OTEL_IMAGE", "ENGRAM_RENAMED_IMAGE", 1)
            )
            renamed = json.loads(baseline_policy)
            renamed["image_inventory"][2]["compose_source_reference"] = renamed["image_inventory"][
                2
            ]["compose_source_reference"].replace("ENGRAM_OTEL_IMAGE", "ENGRAM_RENAMED_IMAGE", 1)
            fixture_policy.write_text(json.dumps(renamed))
            environment = os.environ.copy()
            environment["ENGRAM_RENAMED_IMAGE"] = "attacker/stale:latest"
            completed = verify(
                fixture_policy,
                fixture_compose,
                fixture_root,
                environment=environment,
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("ENGRAM_RENAMED_IMAGE", completed.stderr)

    def test_pulled_external_image_must_match_the_policy_digest(self) -> None:
        reference = (
            "docker.io/library/nats:2.14.4-alpine@sha256:"
            "f2123f533c2b0cada0a5c5ec434fb2b8cfe1cf220215ef9d7517e1372917ad66"
        )
        inspect_payload = [
            {
                "Id": TEST_IMAGE_ID,
                "RepoDigests": [
                    "nats@sha256:f2123f533c2b0cada0a5c5ec434fb2b8cfe1cf220215ef9d7517e1372917ad66"
                ],
            }
        ]

        def verify(payload: object) -> subprocess.CompletedProcess[str]:
            return subprocess.run(
                [
                    "python3",
                    "scripts/verify_container_image_inventory.py",
                    "--verify-inspect",
                    reference,
                ],
                cwd=ROOT,
                input=json.dumps(payload),
                check=False,
                capture_output=True,
                text=True,
            )

        completed = verify(inspect_payload)
        self.assertEqual(completed.returncode, 0)
        self.assertEqual(completed.stdout.strip(), TEST_IMAGE_ID)
        inspect_payload[0]["RepoDigests"] = ["nats@sha256:" + "0" * 64]
        completed = verify(inspect_payload)
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("policy-bound repository digest", completed.stderr)

    def test_migrator_root_context_is_an_exact_source_allowlist(self) -> None:
        ignore_file = ROOT / "deploy/compose/migrator/Dockerfile.dockerignore"
        active_patterns = [
            line.strip()
            for line in ignore_file.read_text().splitlines()
            if line.strip() and not line.lstrip().startswith("#")
        ]
        self.assertEqual(
            active_patterns,
            [
                "**",
                "!db/",
                "!db/container/",
                "!db/container/gosu-wrapper.sh",
                "!deploy/",
                "!deploy/compose/",
                "!deploy/compose/migrator/",
                "!deploy/compose/migrator/Dockerfile",
                "!deploy/compose/migrator/run.sh",
            ],
        )
        self.assertFalse(any(".env" in pattern for pattern in active_patterns))
        self.assertFalse(any(".git" in pattern for pattern in active_patterns))
        self.assertFalse(any(".cache" in pattern for pattern in active_patterns))

    def test_container_gate_rejects_remote_docker_endpoints_before_scanning(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-remote-docker-") as temporary:
            root = Path(temporary)
            fake_docker = root / "docker"
            fake_docker.write_text(
                "#!/bin/sh\n"
                'case "${1:-}:${2:-}" in\n'
                "  context:show) printf '%s\\n' \"${FAKE_DOCKER_CONTEXT:-default}\" ;;\n"
                "  context:inspect) printf '%s\\n' \"${FAKE_DOCKER_ENDPOINT:-unix:///var/run/docker.sock}\" ;;\n"
                "  info:) exit 0 ;;\n"
                "  *) exit 99 ;;\n"
                "esac\n",
                encoding="utf-8",
            )
            fake_docker.chmod(0o755)
            baseline = os.environ.copy()
            baseline.update(
                {
                    "PATH": f"{root}{os.pathsep}{baseline['PATH']}",
                    "ENGRAM_SECURITY_TOOL_CACHE_DIR": str(root / "tools"),
                    "ENGRAM_SECURITY_REPORT_DIR": str(root / "reports"),
                }
            )

            prebuilt_override = baseline.copy()
            prebuilt_override["ENGRAM_SECURITY_MIGRATOR_IMAGE"] = "attacker/stale:latest"
            completed = subprocess.run(
                ["bash", "scripts/security.sh", "container"],
                cwd=ROOT,
                env=prebuilt_override,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("rejects prebuilt image overrides", completed.stderr)

            for variable, value in {
                "COMPOSE_ENV_FILES": "/tmp/hostile.env",
                "COMPOSE_FILE": "/tmp/hostile-compose.yml",
                "COMPOSE_PROFILES": "hostile",
                "COMPOSE_PROJECT_NAME": "hostile-project",
                "ENGRAM_DATABASE_IMAGE": "attacker/stale:latest",
                "ENGRAM_DEV_PROJECT": "hostile-project",
                "ENGRAM_RENAMED_IMAGE": "attacker/stale:latest",
            }.items():
                with self.subTest(variable=variable):
                    overridden = baseline.copy()
                    overridden[variable] = value
                    completed = subprocess.run(
                        ["bash", "scripts/security.sh", "container"],
                        cwd=ROOT,
                        env=overridden,
                        check=False,
                        capture_output=True,
                        text=True,
                    )
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn("rejects ambient Compose", completed.stderr)

            for variable, value in {
                "TRIVY_SEVERITY": "CRITICAL",
                "BUILDX_BUILDER": "attacker-remote",
                "BUILDKIT_HOST": "tcp://attacker.example:1234",
            }.items():
                with self.subTest(variable=variable):
                    overridden = baseline.copy()
                    overridden[variable] = value
                    completed = subprocess.run(
                        ["bash", "scripts/security.sh", "container"],
                        cwd=ROOT,
                        env=overridden,
                        check=False,
                        capture_output=True,
                        text=True,
                    )
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn("rejects TRIVY, Buildx, and BuildKit", completed.stderr)

            explicit_remote = baseline.copy()
            explicit_remote["DOCKER_HOST"] = "tcp://attacker.example:2375"
            completed = subprocess.run(
                ["bash", "scripts/security.sh", "container"],
                cwd=ROOT,
                env=explicit_remote,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("local Unix-socket DOCKER_HOST", completed.stderr)

            remote_context = baseline.copy()
            remote_context.pop("DOCKER_HOST", None)
            remote_context["FAKE_DOCKER_ENDPOINT"] = "tcp://attacker.example:2375"
            completed = subprocess.run(
                ["bash", "scripts/security.sh", "container"],
                cwd=ROOT,
                env=remote_context,
                check=False,
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("refuses non-local Docker endpoint", completed.stderr)

    def test_corrupt_cached_trivy_archive_fails_before_execution(self) -> None:
        machine = platform.machine()
        platform_key = {
            ("Darwin", "x86_64"): "darwin_amd64",
            ("Darwin", "arm64"): "darwin_arm64",
            ("Linux", "x86_64"): "linux_amd64",
            ("Linux", "aarch64"): "linux_arm64",
            ("Linux", "arm64"): "linux_arm64",
        }[(platform.system(), machine)]
        with (ROOT / "versions.lock").open("rb") as handle:
            trivy = tomllib.load(handle)["security"]["trivy"]
        with tempfile.TemporaryDirectory(prefix="engram-trivy-corrupt-") as temporary:
            cache = Path(temporary)
            archive = (
                cache / "trivy" / f"v{trivy['version']}" / trivy["assets"][platform_key]["name"]
            )
            archive.parent.mkdir(parents=True)
            archive.write_text("not a release archive\n", encoding="utf-8")
            environment = os.environ.copy()
            environment.update(
                {
                    "ENGRAM_SECURITY_NO_DOWNLOAD": "1",
                    "ENGRAM_SECURITY_TOOL_CACHE_DIR": str(cache),
                }
            )
            completed = subprocess.run(
                ["bash", "scripts/security.sh", "tool-version", "trivy"],
                cwd=ROOT,
                env=environment,
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("archive size mismatch", completed.stderr)

    def test_empty_container_reports_cannot_masquerade_as_clean(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-empty-container-reports-") as temporary:
            report = Path(temporary) / "empty.json"
            report.write_text("{}\n", encoding="utf-8")
            image_inspect = Path(temporary) / "image-inspect.json"
            image_inspect.write_text(json.dumps(docker_inspect_payload()), encoding="utf-8")
            completed = subprocess.run(
                [
                    "python3",
                    "scripts/verify_container_scan_reports.py",
                    "--inventory",
                    str(report),
                    "--actionable-vulnerabilities",
                    str(report),
                    "--secrets",
                    str(report),
                    "--misconfigurations",
                    str(report),
                    "--sbom",
                    str(report),
                    "--image-inspect",
                    str(image_inspect),
                    "--image-source",
                    "repository-build",
                    "--image-id",
                    "database",
                    "--expected-image-reference",
                    TEST_IMAGE_REFERENCE,
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("failed closed", completed.stderr)

    def test_empty_image_receipts_require_real_ids_times_and_complete_metadata(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            trivy_version = tomllib.load(handle)["security"]["trivy"]["version"]
        base_report = {
            "SchemaVersion": 2,
            "ArtifactName": TEST_ARTIFACT_NAME,
            "ArtifactType": "container_image",
            "ArtifactID": TEST_IMAGE_ID,
            "Metadata": complete_image_metadata(),
            "Results": [],
            "ReportID": TEST_REPORT_ID,
            "CreatedAt": TEST_CREATED_AT,
            "Trivy": {"Version": trivy_version},
        }
        zero_component_sbom = cyclonedx_sbom(trivy_version=trivy_version)
        misconfigurations = {
            **base_report,
            "ArtifactName": "Dockerfile",
            "ArtifactType": "filesystem",
            "ArtifactID": "",
            "Results": [
                {
                    "Target": "Dockerfile",
                    "Class": "config",
                    "Type": "dockerfile",
                    "MisconfSummary": {"Successes": 1, "Failures": 0},
                }
            ],
        }
        with tempfile.TemporaryDirectory(prefix="engram-empty-image-receipts-") as temporary:
            root = Path(temporary)
            paths = {
                name: root / f"{name}.json"
                for name in (
                    "inventory",
                    "actionable",
                    "secrets",
                    "misconfigurations",
                    "sbom",
                    "inspect",
                )
            }
            paths["misconfigurations"].write_text(json.dumps(misconfigurations))
            paths["inspect"].write_text(json.dumps(docker_inspect_payload()))

            def verify(
                report: dict,
                sbom: dict = zero_component_sbom,
                *,
                preserve_report_id: bool = False,
            ) -> subprocess.CompletedProcess[str]:
                for name in ("inventory", "actionable", "secrets"):
                    payload = dict(report)
                    if not preserve_report_id:
                        payload["ReportID"] = TEST_REPORT_IDS[name]
                    paths[name].write_text(json.dumps(payload))
                paths["sbom"].write_text(json.dumps(sbom))
                return run_container_report_verifier(
                    paths,
                    image_source="external",
                    include_misconfigurations=False,
                )

            completed = verify(base_report)
            self.assertEqual(completed.returncode, 0, completed.stderr)
            self.assertIn("0 SBOM components", completed.stdout)

            for name in ("inventory", "actionable", "secrets"):
                metadata = {
                    **complete_image_metadata(),
                    "OS": {"Family": "alpine", "Name": "3.20.8", "EOSL": True},
                }
                if name == "secrets":
                    metadata["OS"].pop("EOSL")
                paths[name].write_text(
                    json.dumps(
                        {
                            **base_report,
                            "Metadata": metadata,
                            "ReportID": TEST_REPORT_IDS[name],
                        }
                    )
                )
            paths["sbom"].write_text(json.dumps(zero_component_sbom))
            completed = run_container_report_verifier(
                paths, image_source="external", include_misconfigurations=False
            )
            self.assertEqual(completed.returncode, 0, completed.stderr)

            actionable_metadata = {
                **complete_image_metadata(),
                "OS": {"Family": "alpine", "Name": "3.20.8", "EOSL": False},
            }
            paths["actionable"].write_text(
                json.dumps(
                    {
                        **base_report,
                        "Metadata": actionable_metadata,
                        "ReportID": TEST_REPORT_IDS["actionable"],
                    }
                )
            )
            completed = run_container_report_verifier(
                paths, image_source="external", include_misconfigurations=False
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("different immutable image metadata", completed.stderr)

            for name in ("inventory", "actionable", "secrets"):
                malformed_metadata = {
                    **complete_image_metadata(),
                    "OS": {"Family": "alpine", "Name": "3.20.8", "EOSL": "true"},
                }
                paths[name].write_text(
                    json.dumps(
                        {
                            **base_report,
                            "Metadata": malformed_metadata,
                            "ReportID": TEST_REPORT_IDS[name],
                        }
                    )
                )
            completed = run_container_report_verifier(
                paths, image_source="external", include_misconfigurations=False
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("malformed EOSL annotation", completed.stderr)

            secondary_repo_digest = "engram-security-test@sha256:" + "8" * 64
            report_repo_digests = [secondary_repo_digest, TEST_EXTERNAL_REPO_DIGEST]
            inspect_repo_digests = list(reversed(report_repo_digests))
            multi_digest_report = {
                **base_report,
                "Metadata": complete_image_metadata(repo_digests=report_repo_digests),
            }
            multi_digest_sbom = cyclonedx_sbom(
                trivy_version=trivy_version,
                repo_digests=report_repo_digests,
            )
            paths["inspect"].write_text(
                json.dumps(docker_inspect_payload(repo_digests=inspect_repo_digests))
            )
            completed = verify(multi_digest_report, multi_digest_sbom)
            self.assertEqual(completed.returncode, 0, completed.stderr)
            paths["inspect"].write_text(json.dumps(docker_inspect_payload()))

            hostile_all_empty = {
                **base_report,
                "Metadata": {"ImageID": TEST_IMAGE_ID},
                "ReportID": "not-proof",
                "CreatedAt": "not-a-time",
            }
            completed = verify(hostile_all_empty, preserve_report_id=True)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("UUIDv7", completed.stderr)

            malformed_top_level = (
                ("non-Trivy report ID", "ReportID", "not-proof", "UUIDv7"),
                (
                    "wrong UUID version",
                    "ReportID",
                    "019fcfc4-69a7-4318-9196-4995748389f9",
                    "UUIDv7",
                ),
                ("missing timestamp", "CreatedAt", None, "RFC3339"),
                ("malformed timestamp", "CreatedAt", "not-a-time", "RFC3339"),
                (
                    "timestamp without zone",
                    "CreatedAt",
                    "2026-08-05T08:03:03",
                    "RFC3339",
                ),
                (
                    "impossible timestamp",
                    "CreatedAt",
                    "2026-02-30T08:03:03Z",
                    "RFC3339",
                ),
            )
            for label, field, value, expected in malformed_top_level:
                with self.subTest(label=label):
                    candidate = dict(base_report)
                    if value is None:
                        candidate.pop(field)
                    else:
                        candidate[field] = value
                    completed = verify(candidate, preserve_report_id=field == "ReportID")
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn(expected, completed.stderr)

            metadata = complete_image_metadata()
            malformed_metadata = (
                ("missing metadata", None, "complete image metadata"),
                (
                    "truncated image ID",
                    {**metadata, "ImageID": "sha256:"},
                    "metadata image ID",
                ),
                (
                    "missing metadata reference",
                    {key: value for key, value in metadata.items() if key != "Reference"},
                    "metadata reference",
                ),
                (
                    "missing size",
                    {key: value for key, value in metadata.items() if key != "Size"},
                    "image size",
                ),
                ("zero size", {**metadata, "Size": 0}, "image size"),
                (
                    "truncated config",
                    {**metadata, "ImageConfig": {"architecture": "arm64", "os": "linux"}},
                    "runtime image config",
                ),
                ("missing layers", {**metadata, "Layers": []}, "image layers"),
                (
                    "truncated layer digest",
                    {
                        **metadata,
                        "Layers": [{**metadata["Layers"][0], "Digest": "sha256:"}],
                    },
                    "malformed digest",
                ),
                (
                    "mismatched layer identity",
                    {
                        **metadata,
                        "Layers": [{**metadata["Layers"][0], "DiffID": "sha256:" + "d" * 64}],
                    },
                    "do not match",
                ),
            )
            for label, candidate_metadata, expected in malformed_metadata:
                with self.subTest(label=label):
                    candidate = dict(base_report)
                    if candidate_metadata is None:
                        candidate.pop("Metadata")
                    else:
                        candidate["Metadata"] = candidate_metadata
                    completed = verify(candidate)
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn(expected, completed.stderr)

            wrong_root_sbom = json.loads(json.dumps(zero_component_sbom))
            wrong_root_sbom["metadata"]["component"]["purl"] = "pkg:oci/test@sha256:" + "d" * 64
            completed = verify(base_report, wrong_root_sbom)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("does not bind the inspected repository digest", completed.stderr)

            completed = verify(base_report, preserve_report_id=True)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("distinct identities", completed.stderr)

            for name in ("inventory", "actionable", "secrets"):
                payload = {**base_report, "ReportID": TEST_REPORT_IDS[name]}
                if name == "actionable":
                    payload["Metadata"] = {**complete_image_metadata(), "Size": 2048}
                paths[name].write_text(json.dumps(payload))
            paths["sbom"].write_text(json.dumps(zero_component_sbom))
            completed = run_container_report_verifier(
                paths, image_source="external", include_misconfigurations=False
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("different immutable image metadata", completed.stderr)

            contentful_report = {
                **base_report,
                "Metadata": {
                    **complete_image_metadata(),
                    "OS": {"Family": "alpine", "Name": "3.22.5"},
                },
                "Results": [
                    {
                        "Target": TEST_ARTIFACT_NAME,
                        "Class": "os-pkgs",
                        "Type": "linux",
                        "Packages": [
                            {
                                "ID": "busybox@1.37.0",
                                "Name": "busybox",
                                "Version": "1.37.0",
                                "Identifier": {
                                    "PURL": "pkg:generic/busybox@1.37.0",
                                    "UID": "18b157406ef90a65",
                                },
                                "Licenses": ["GPL-2.0-only"],
                                "Layer": {
                                    "Digest": "sha256:" + "c" * 64,
                                    "DiffID": TEST_DIFF_ID,
                                },
                            }
                        ],
                    }
                ],
            }
            completed = verify(contentful_report)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("Zero-component SBOM", completed.stderr)

            incomplete_contentful = {
                **contentful_report,
                "Metadata": {"ImageID": TEST_IMAGE_ID},
            }
            completed = verify(
                incomplete_contentful,
                cyclonedx_sbom(
                    trivy_version=trivy_version,
                    components=[
                        {
                            "bom-ref": "pkg:generic/busybox@1.37.0",
                            "type": "library",
                            "name": "busybox",
                            "version": "1.37.0",
                        }
                    ],
                ),
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("metadata reference", completed.stderr)

            sbom_mutations = {
                "schema": ("$schema", None, "CycloneDX 1.6 schema"),
                "spec": ("specVersion", "1.5", "CycloneDX 1.6 schema"),
                "serial": ("serialNumber", "urn:uuid:not-proof", "UUID serial"),
                "version": ("version", 0, "document version"),
                "dependencies": ("dependencies", None, "dependency inventory"),
                "vulnerabilities": ("vulnerabilities", None, "vulnerability inventory"),
            }
            for label, (field, value, expected) in sbom_mutations.items():
                with self.subTest(sbom_envelope=label):
                    candidate_sbom = json.loads(json.dumps(zero_component_sbom))
                    if value is None:
                        candidate_sbom.pop(field)
                    else:
                        candidate_sbom[field] = value
                    completed = verify(base_report, candidate_sbom)
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn(expected, completed.stderr)

            malformed_timestamp = json.loads(json.dumps(zero_component_sbom))
            malformed_timestamp["metadata"]["timestamp"] = "not-a-time"
            completed = verify(base_report, malformed_timestamp)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("RFC3339", completed.stderr)

            malformed_tool = json.loads(json.dumps(zero_component_sbom))
            malformed_tool["metadata"]["tools"]["components"][0].pop("group")
            completed = verify(base_report, malformed_tool)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("Trivy tool envelope", completed.stderr)

            missing_root_identity = json.loads(json.dumps(zero_component_sbom))
            missing_root_identity["metadata"]["component"]["properties"] = [
                item
                for item in missing_root_identity["metadata"]["component"]["properties"]
                if item["name"] != "aquasecurity:trivy:ImageID"
            ]
            completed = verify(base_report, missing_root_identity)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("ImageID binding", completed.stderr)

            for property_name, expected in (
                ("aquasecurity:trivy:RepoDigest", "root repository digests"),
                ("aquasecurity:trivy:RepoTag", "root repository tags"),
            ):
                with self.subTest(missing_root_property=property_name):
                    candidate_sbom = json.loads(json.dumps(zero_component_sbom))
                    candidate_sbom["metadata"]["component"]["properties"] = [
                        item
                        for item in candidate_sbom["metadata"]["component"]["properties"]
                        if item["name"] != property_name
                    ]
                    completed = verify(base_report, candidate_sbom)
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn(expected, completed.stderr)

    def test_sbom_must_exactly_match_trivy_package_inventory(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            trivy_version = tomllib.load(handle)["security"]["trivy"]["version"]
        package_purl = "pkg:apk/alpine/busybox@1.37.0-r20?arch=aarch64&distro=3.22.5"
        package = {
            "ID": "busybox@1.37.0-r20",
            "Name": "busybox",
            "Version": "1.37.0-r20",
            "Digest": "sha1:" + "a" * 40,
            "Identifier": {"PURL": package_purl, "UID": "6fddbe2bdd143463"},
            "Licenses": ["GPL-2.0-only"],
            "Layer": {
                "Digest": "sha256:" + "c" * 64,
                "DiffID": TEST_DIFF_ID,
            },
        }
        package_result = {
            "Target": f"{TEST_ARTIFACT_NAME} (alpine 3.22.5)",
            "Class": "os-pkgs",
            "Type": "alpine",
            "Packages": [package],
        }
        metadata = {
            **complete_image_metadata(),
            "OS": {"Family": "alpine", "Name": "3.22.5"},
        }

        def report(*, report_id: str, results: list[dict]) -> dict:
            return {
                "SchemaVersion": 2,
                "ArtifactName": TEST_ARTIFACT_NAME,
                "ArtifactType": "container_image",
                "ArtifactID": TEST_IMAGE_ID,
                "Metadata": metadata,
                "Results": results,
                "ReportID": report_id,
                "CreatedAt": TEST_CREATED_AT,
                "Trivy": {"Version": trivy_version},
            }

        target_component = {
            "bom-ref": "4d843a3d-382f-4ff0-a376-23f0c4fcb69d",
            "type": "operating-system",
            "name": "alpine",
            "version": "3.22.5",
            "properties": [
                {"name": "aquasecurity:trivy:Class", "value": "os-pkgs"},
                {"name": "aquasecurity:trivy:Type", "value": "alpine"},
            ],
        }
        package_component = {
            "bom-ref": package_purl,
            "type": "library",
            "name": "busybox",
            "version": "1.37.0-r20",
            "purl": package_purl,
            "licenses": [{"license": {"id": "GPL-2.0-only"}}],
            "hashes": [{"alg": "SHA-1", "content": "a" * 40}],
            "properties": [
                {"name": "aquasecurity:trivy:LayerDiffID", "value": TEST_DIFF_ID},
                {
                    "name": "aquasecurity:trivy:LayerDigest",
                    "value": "sha256:" + "c" * 64,
                },
                {
                    "name": "aquasecurity:trivy:PkgID",
                    "value": "busybox@1.37.0-r20",
                },
                {"name": "aquasecurity:trivy:PkgType", "value": "alpine"},
            ],
        }
        node_purl = "pkg:npm/example@1.0.0"
        node_package = {
            "ID": "example@1.0.0",
            "Name": "example",
            "Version": "1.0.0",
            "Digest": "sha1:" + "b" * 40,
            "FilePath": "usr/share/example/package.json",
            "Licenses": ["MIT"],
            "Identifier": {"PURL": node_purl, "UID": "6fddbe2bdd143464"},
            "Layer": {
                "Digest": "sha256:" + "c" * 64,
                "DiffID": TEST_DIFF_ID,
            },
        }
        node_result = {
            "Target": "Node.js",
            "Class": "lang-pkgs",
            "Type": "node-pkg",
            "Packages": [node_package],
        }
        node_component = {
            "bom-ref": node_purl,
            "type": "library",
            "name": "example",
            "version": "1.0.0",
            "purl": node_purl,
            "licenses": [{"license": {"id": "MIT"}}],
            "hashes": [{"alg": "SHA-1", "content": "b" * 40}],
            "properties": [
                {
                    "name": "aquasecurity:trivy:FilePath",
                    "value": "usr/share/example/package.json",
                },
                {"name": "aquasecurity:trivy:LayerDiffID", "value": TEST_DIFF_ID},
                {
                    "name": "aquasecurity:trivy:LayerDigest",
                    "value": "sha256:" + "c" * 64,
                },
                {"name": "aquasecurity:trivy:PkgID", "value": "example@1.0.0"},
                {"name": "aquasecurity:trivy:PkgType", "value": "node-pkg"},
            ],
        }
        valid_sbom = cyclonedx_sbom(
            trivy_version=trivy_version,
            components=[target_component, package_component, node_component],
        )
        root_reference = valid_sbom["metadata"]["component"]["bom-ref"]
        valid_sbom["dependencies"] = [
            {"ref": root_reference, "dependsOn": [target_component["bom-ref"], node_purl]},
            {"ref": target_component["bom-ref"], "dependsOn": [package_purl]},
            {"ref": package_purl, "dependsOn": []},
            {"ref": node_purl, "dependsOn": []},
        ]

        go_purl = "pkg:golang/stdlib@v1.26.7"
        go_targets = (
            ("usr/local/bin/first", "github.com/example/first@v1.0.0", "first"),
            ("usr/local/bin/second", "github.com/example/second@v1.0.0", "second"),
        )
        go_target_refs = (
            "6e5a9323-c9fb-4638-9429-88788b900681",
            "6229e0aa-2a8f-4325-94c7-5fbcf2491b4f",
        )
        go_root_purls = (
            "pkg:golang/github.com/example/first@v1.0.0",
            "pkg:golang/github.com/example/second@v1.0.0",
        )
        go_occurrence_refs = (
            "346b3789-e2a4-4b6c-87b6-a93086d0a368",
            "5b570494-3e5d-43d4-bf70-176635320710",
        )
        go_results: list[dict] = []
        go_components: list[dict] = []
        go_dependencies: list[dict] = []
        for index, ((target, package_id, name), target_ref, root_purl, occurrence_ref) in enumerate(
            zip(go_targets, go_target_refs, go_root_purls, go_occurrence_refs, strict=True)
        ):
            root_id = package_id
            packages = [
                {
                    "ID": root_id,
                    "Name": f"github.com/example/{name}",
                    "Version": "v1.0.0",
                    "Relationship": "root",
                    "DependsOn": ["stdlib@v1.26.7"],
                    "Identifier": {"PURL": root_purl, "UID": f"root-{index}"},
                    "Layer": {
                        "Digest": "sha256:" + "c" * 64,
                        "DiffID": TEST_DIFF_ID,
                    },
                },
                {
                    "ID": "stdlib@v1.26.7",
                    "Name": "stdlib",
                    "Version": "v1.26.7",
                    "Identifier": {"PURL": go_purl, "UID": f"stdlib-{index}"},
                    "Layer": {
                        "Digest": "sha256:" + "c" * 64,
                        "DiffID": TEST_DIFF_ID,
                    },
                },
            ]
            if index == 0:
                packages[0]["DependsOn"].append("./cliext")
                packages.append(
                    {
                        "ID": "./cliext",
                        "Name": "./cliext",
                        "Identifier": {"UID": "cliext-0"},
                        "Layer": {
                            "Digest": "sha256:" + "c" * 64,
                            "DiffID": TEST_DIFF_ID,
                        },
                    }
                )
            go_results.append(
                {"Target": target, "Class": "lang-pkgs", "Type": "gobinary", "Packages": packages}
            )
            go_components.extend(
                [
                    {
                        "bom-ref": target_ref,
                        "type": "application",
                        "name": target,
                        "properties": [
                            {"name": "aquasecurity:trivy:Class", "value": "lang-pkgs"},
                            {"name": "aquasecurity:trivy:Type", "value": "gobinary"},
                        ],
                    },
                    {
                        "bom-ref": root_purl,
                        "type": "library",
                        "name": f"github.com/example/{name}",
                        "version": "v1.0.0",
                        "purl": root_purl,
                        "properties": [
                            {"name": "aquasecurity:trivy:LayerDiffID", "value": TEST_DIFF_ID},
                            {
                                "name": "aquasecurity:trivy:LayerDigest",
                                "value": "sha256:" + "c" * 64,
                            },
                            {"name": "aquasecurity:trivy:PkgID", "value": root_id},
                            {"name": "aquasecurity:trivy:PkgType", "value": "gobinary"},
                        ],
                    },
                    {
                        "bom-ref": occurrence_ref,
                        "type": "library",
                        "name": "stdlib",
                        "version": "v1.26.7",
                        "purl": go_purl,
                        "properties": [
                            {"name": "aquasecurity:trivy:LayerDiffID", "value": TEST_DIFF_ID},
                            {
                                "name": "aquasecurity:trivy:LayerDigest",
                                "value": "sha256:" + "c" * 64,
                            },
                            {"name": "aquasecurity:trivy:PkgID", "value": "stdlib@v1.26.7"},
                            {"name": "aquasecurity:trivy:PkgType", "value": "gobinary"},
                        ],
                    },
                ]
            )
            target_dependencies = [root_purl]
            root_dependencies = [occurrence_ref]
            if index == 0:
                go_components.append(
                    {
                        "bom-ref": "1522ec6f-817a-4088-90a2-5588ec0085c1",
                        "type": "library",
                        "name": "./cliext",
                        "properties": [
                            {"name": "aquasecurity:trivy:LayerDiffID", "value": TEST_DIFF_ID},
                            {
                                "name": "aquasecurity:trivy:LayerDigest",
                                "value": "sha256:" + "c" * 64,
                            },
                            {"name": "aquasecurity:trivy:PkgID", "value": "./cliext"},
                            {"name": "aquasecurity:trivy:PkgType", "value": "gobinary"},
                        ],
                    }
                )
                root_dependencies.append("1522ec6f-817a-4088-90a2-5588ec0085c1")
                go_dependencies.append(
                    {"ref": "1522ec6f-817a-4088-90a2-5588ec0085c1", "dependsOn": []}
                )
            go_dependencies.extend(
                [
                    {"ref": target_ref, "dependsOn": target_dependencies},
                    {"ref": root_purl, "dependsOn": root_dependencies},
                    {"ref": occurrence_ref, "dependsOn": []},
                ]
            )
        valid_sbom["components"].extend(go_components)
        valid_sbom["dependencies"].extend(go_dependencies)
        valid_sbom["dependencies"][0]["dependsOn"].extend(go_target_refs)

        with tempfile.TemporaryDirectory(prefix="engram-sbom-package-inventory-") as temporary:
            root = Path(temporary)
            paths = {
                name: root / f"{name}.json"
                for name in ("inventory", "actionable", "secrets", "sbom", "inspect")
            }
            paths["inventory"].write_text(
                json.dumps(
                    report(
                        report_id=TEST_REPORT_IDS["inventory"],
                        results=[package_result, node_result, *go_results],
                    )
                ),
                encoding="utf-8",
            )
            paths["actionable"].write_text(
                json.dumps(
                    report(
                        report_id=TEST_REPORT_IDS["actionable"],
                        results=[package_result, node_result, *go_results],
                    )
                ),
                encoding="utf-8",
            )
            paths["secrets"].write_text(
                json.dumps(report(report_id=TEST_REPORT_IDS["secrets"], results=[])),
                encoding="utf-8",
            )
            paths["inspect"].write_text(json.dumps(docker_inspect_payload()), encoding="utf-8")

            def verify(sbom: dict) -> subprocess.CompletedProcess[str]:
                paths["sbom"].write_text(json.dumps(sbom), encoding="utf-8")
                return run_container_report_verifier(
                    paths, image_source="external", include_misconfigurations=False
                )

            completed = verify(valid_sbom)
            self.assertEqual(completed.returncode, 0, completed.stderr)

            exact_binding_mutations = {
                "mutated package digest": lambda candidate: candidate["components"][1].update(
                    {"hashes": [{"alg": "SHA-1", "content": "b" * 40}]}
                ),
                "removed Node file path": lambda candidate: candidate["components"][2].update(
                    {
                        "properties": [
                            item
                            for item in candidate["components"][2]["properties"]
                            if item["name"] != "aquasecurity:trivy:FilePath"
                        ]
                    }
                ),
                "dropped package edge": lambda candidate: candidate["dependencies"][1].update(
                    {"dependsOn": []}
                ),
                "direct package moved behind target": lambda candidate: candidate["dependencies"][
                    0
                ].update({"dependsOn": [target_component["bom-ref"]]}),
                "dropped duplicate Go occurrence": lambda candidate: candidate["components"].pop(
                    next(
                        index
                        for index, component in enumerate(candidate["components"])
                        if component.get("bom-ref") == go_occurrence_refs[1]
                    )
                ),
                "mutated no-PURL package ID": lambda candidate: next(
                    component
                    for component in candidate["components"]
                    if component.get("bom-ref") == "1522ec6f-817a-4088-90a2-5588ec0085c1"
                )["properties"][2].update({"value": "./attacker"}),
                "nested attacker package": lambda candidate: candidate["components"][1].update(
                    {"components": [{**package_component, "name": "nested-attacker"}]}
                ),
                "nested root package": lambda candidate: candidate["metadata"]["component"].update(
                    {"components": [{**package_component, "name": "nested-attacker"}]}
                ),
                "nested tool package": lambda candidate: candidate["metadata"]["tools"][
                    "components"
                ][0].update({"components": [{**package_component, "name": "nested-attacker"}]}),
            }
            for label, mutate in exact_binding_mutations.items():
                with self.subTest(label=label):
                    candidate = copy.deepcopy(valid_sbom)
                    mutate(candidate)
                    completed = verify(candidate)
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertRegex(completed.stderr.lower(), r"package|dependenc|component")

            hostile_sboms = {
                "dropped package": cyclonedx_sbom(
                    trivy_version=trivy_version,
                    components=[target_component],
                ),
                "extra package": cyclonedx_sbom(
                    trivy_version=trivy_version,
                    components=[
                        target_component,
                        package_component,
                        {
                            **package_component,
                            "bom-ref": "pkg:apk/alpine/attacker@1.0",
                            "name": "attacker",
                            "version": "1.0",
                            "purl": "pkg:apk/alpine/attacker@1.0",
                            "properties": [
                                *package_component["properties"][:-2],
                                {
                                    "name": "aquasecurity:trivy:PkgID",
                                    "value": "attacker@1.0",
                                },
                                {
                                    "name": "aquasecurity:trivy:PkgType",
                                    "value": "alpine",
                                },
                            ],
                        },
                    ],
                ),
                "mutated version": cyclonedx_sbom(
                    trivy_version=trivy_version,
                    components=[
                        target_component,
                        {**package_component, "version": "1.37.0-r19"},
                    ],
                ),
                "mutated license": cyclonedx_sbom(
                    trivy_version=trivy_version,
                    components=[
                        target_component,
                        {
                            **package_component,
                            "licenses": [{"license": {"id": "MIT"}}],
                        },
                    ],
                ),
                "malformed package hash": cyclonedx_sbom(
                    trivy_version=trivy_version,
                    components=[
                        target_component,
                        {
                            **package_component,
                            "hashes": [{"alg": "SHA-1", "content": "not-a-hash"}],
                        },
                    ],
                ),
                "dropped scan target": cyclonedx_sbom(
                    trivy_version=trivy_version,
                    components=[package_component],
                ),
            }
            for label, candidate in hostile_sboms.items():
                with self.subTest(label=label):
                    completed = verify(candidate)
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn("package inventory", completed.stderr)

            base_inventory = json.loads(paths["inventory"].read_text(encoding="utf-8"))
            hostile_inventories = {
                "missing package list": [
                    {key: value for key, value in package_result.items() if key != "Packages"}
                ],
                "missing package UID": [
                    {
                        **package_result,
                        "Packages": [
                            {
                                **package,
                                "Identifier": {"PURL": package_purl},
                            }
                        ],
                    }
                ],
                "package-bearing unsupported class": [
                    package_result,
                    node_result,
                    *go_results,
                    {
                        "Target": "custom",
                        "Class": "custom",
                        "Type": "custom",
                        "Packages": [package],
                    },
                ],
            }
            for label, results in hostile_inventories.items():
                with self.subTest(label=label):
                    paths["inventory"].write_text(
                        json.dumps({**base_inventory, "Results": results}),
                        encoding="utf-8",
                    )
                    completed = verify(valid_sbom)
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn("inventory result", completed.stderr)
            paths["inventory"].write_text(json.dumps(base_inventory), encoding="utf-8")

            base_actionable = json.loads(paths["actionable"].read_text(encoding="utf-8"))
            aligned_evidence_mutations = {
                "stripped layer": (
                    lambda candidate: candidate["Results"][1]["Packages"][0].pop("Layer"),
                    lambda candidate: candidate["components"][2].update(
                        {
                            "properties": [
                                item
                                for item in candidate["components"][2]["properties"]
                                if item["name"]
                                not in {
                                    "aquasecurity:trivy:LayerDigest",
                                    "aquasecurity:trivy:LayerDiffID",
                                }
                            ]
                        }
                    ),
                ),
                "stripped Alpine digest": (
                    lambda candidate: candidate["Results"][0]["Packages"][0].pop("Digest"),
                    lambda candidate: candidate["components"][1].pop("hashes"),
                ),
                "stripped Node license evidence": (
                    lambda candidate: candidate["Results"][1]["Packages"][0].pop("Licenses"),
                    lambda candidate: candidate["components"][2].pop("licenses"),
                ),
                "erased Go root relationship": (
                    lambda candidate: candidate["Results"][2]["Packages"][0].pop("Relationship"),
                    lambda _candidate: None,
                ),
            }
            for label, (mutate_report, mutate_sbom) in aligned_evidence_mutations.items():
                with self.subTest(label=label):
                    inventory = copy.deepcopy(base_inventory)
                    actionable = copy.deepcopy(base_actionable)
                    sbom = copy.deepcopy(valid_sbom)
                    mutate_report(inventory)
                    mutate_report(actionable)
                    mutate_sbom(sbom)
                    paths["inventory"].write_text(json.dumps(inventory), encoding="utf-8")
                    paths["actionable"].write_text(json.dumps(actionable), encoding="utf-8")
                    completed = verify(sbom)
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertRegex(completed.stderr.lower(), r"inventory|package|target")
            paths["inventory"].write_text(json.dumps(base_inventory), encoding="utf-8")
            paths["actionable"].write_text(json.dumps(base_actionable), encoding="utf-8")

            drifted_actionable = json.loads(json.dumps(base_actionable))
            drifted_actionable["Results"][0]["Packages"][0]["Version"] = "1.37.0-r19"
            paths["actionable"].write_text(json.dumps(drifted_actionable), encoding="utf-8")
            completed = verify(valid_sbom)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("actionable package inventory differs", completed.stderr)
            paths["actionable"].write_text(json.dumps(base_actionable), encoding="utf-8")

    def test_grafana_vex_retains_exact_raw_findings_and_fails_closed(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            trivy_version = tomllib.load(handle)["security"]["trivy"]["version"]
        image_reference = "engram-security-grafana:local"
        tempo_version = "v1.5.1-0.20260427112133-525d1bab07e0"
        tempo_purl = f"pkg:golang/github.com/grafana/tempo@{tempo_version}"
        metadata = complete_image_metadata(
            reference=image_reference,
            repo_tags=[image_reference],
            repo_digests=[],
        )
        vulnerabilities = [
            {
                "VulnerabilityID": advisory_id,
                "PkgName": "github.com/grafana/tempo",
                "PkgID": f"github.com/grafana/tempo@{tempo_version}",
                "PkgIdentifier": {"PURL": tempo_purl, "UID": "18b157406ef90a65"},
                "InstalledVersion": tempo_version,
                "FixedVersion": fixed_version,
                "Status": "fixed",
                "Severity": "HIGH",
            }
            for advisory_id, fixed_version in (
                ("CVE-2026-21728", "2.8.4, 2.9.2, 2.10.2"),
                ("CVE-2026-28377", "2.10.3"),
            )
        ]

        def image_report(*, results: list[dict] | None = None) -> dict:
            return {
                "SchemaVersion": 2,
                "ArtifactName": TEST_ARTIFACT_NAME,
                "ArtifactType": "container_image",
                "ArtifactID": TEST_IMAGE_ID,
                "Metadata": metadata,
                "Results": [] if results is None else results,
                "CreatedAt": TEST_CREATED_AT,
                "Trivy": {"Version": trivy_version},
            }

        finding_result = {
            "Target": "usr/share/grafana/bin/grafana",
            "Class": "lang-pkgs",
            "Type": "gobinary",
            "Packages": [
                {
                    "ID": f"github.com/grafana/tempo@{tempo_version}",
                    "Name": "github.com/grafana/tempo",
                    "Version": tempo_version,
                    "Relationship": "root",
                    "Identifier": {"PURL": tempo_purl, "UID": "18b157406ef90a65"},
                    "Layer": {
                        "Digest": "sha256:" + "c" * 64,
                        "DiffID": TEST_DIFF_ID,
                    },
                }
            ],
            "Vulnerabilities": vulnerabilities,
        }
        expected_dockerfile = "deploy/compose/grafana/Dockerfile"
        misconfigurations = {
            **image_report(),
            "ArtifactName": expected_dockerfile,
            "ArtifactType": "filesystem",
            "ArtifactID": "",
            "Metadata": {},
            "ReportID": "019fcfc4-69ab-7318-9196-4995748389f9",
            "Results": [
                {
                    "Target": "Dockerfile",
                    "Class": "config",
                    "Type": "dockerfile",
                    "MisconfSummary": {"Successes": 1, "Failures": 0},
                }
            ],
        }
        with tempfile.TemporaryDirectory(prefix="engram-grafana-vex-") as temporary:
            fixture_root = Path(temporary)
            paths = {
                name: fixture_root / f"{name}.json"
                for name in (
                    "inventory",
                    "actionable",
                    "secrets",
                    "misconfigurations",
                    "sbom",
                    "inspect",
                    "vex_document",
                    "vex_adjudicated",
                )
            }
            paths["inventory"].write_text(
                json.dumps(
                    {
                        **image_report(results=[finding_result]),
                        "ReportID": TEST_REPORT_IDS["inventory"],
                    }
                ),
                encoding="utf-8",
            )
            paths["actionable"].write_text(
                json.dumps(
                    {
                        **image_report(results=[finding_result]),
                        "ReportID": TEST_REPORT_IDS["actionable"],
                    }
                ),
                encoding="utf-8",
            )
            paths["secrets"].write_text(
                json.dumps({**image_report(), "ReportID": TEST_REPORT_IDS["secrets"]}),
                encoding="utf-8",
            )
            paths["misconfigurations"].write_text(json.dumps(misconfigurations), encoding="utf-8")
            grafana_sbom = cyclonedx_sbom(
                trivy_version=trivy_version,
                image_reference=image_reference,
                repo_tags=[image_reference],
                repo_digests=[],
                components=[
                    {
                        "bom-ref": "4d843a3d-382f-4ff0-a376-23f0c4fcb69e",
                        "type": "application",
                        "name": finding_result["Target"],
                        "properties": [
                            {
                                "name": "aquasecurity:trivy:Class",
                                "value": finding_result["Class"],
                            },
                            {
                                "name": "aquasecurity:trivy:Type",
                                "value": finding_result["Type"],
                            },
                        ],
                    },
                    {
                        "bom-ref": tempo_purl,
                        "type": "library",
                        "name": "github.com/grafana/tempo",
                        "version": tempo_version,
                        "purl": tempo_purl,
                        "properties": [
                            {
                                "name": "aquasecurity:trivy:LayerDiffID",
                                "value": TEST_DIFF_ID,
                            },
                            {
                                "name": "aquasecurity:trivy:LayerDigest",
                                "value": "sha256:" + "c" * 64,
                            },
                            {
                                "name": "aquasecurity:trivy:PkgID",
                                "value": f"github.com/grafana/tempo@{tempo_version}",
                            },
                            {
                                "name": "aquasecurity:trivy:PkgType",
                                "value": "gobinary",
                            },
                        ],
                    },
                ],
            )
            grafana_root = grafana_sbom["metadata"]["component"]["bom-ref"]
            grafana_target = grafana_sbom["components"][0]["bom-ref"]
            grafana_sbom["dependencies"] = [
                {"ref": grafana_root, "dependsOn": [grafana_target]},
                {"ref": grafana_target, "dependsOn": [tempo_purl]},
                {"ref": tempo_purl, "dependsOn": []},
            ]
            paths["sbom"].write_text(json.dumps(grafana_sbom), encoding="utf-8")
            paths["inspect"].write_text(
                json.dumps(
                    docker_inspect_payload(
                        repo_tags=[image_reference],
                        repo_digests=[],
                    )
                ),
                encoding="utf-8",
            )
            paths["vex_document"].write_bytes(
                (ROOT / "config/grafana-tempo.openvex.json").read_bytes()
            )
            paths["vex_adjudicated"].write_text(
                json.dumps(
                    {
                        **image_report(
                            results=[
                                {
                                    "Target": finding_result["Target"],
                                    "Class": finding_result["Class"],
                                    "Type": finding_result["Type"],
                                    "Packages": finding_result["Packages"],
                                    "ExperimentalModifiedFindings": [
                                        {
                                            "Type": "vulnerability",
                                            "Status": "fixed",
                                            "Statement": "",
                                            "Source": str(paths["vex_document"]),
                                            "Finding": finding,
                                        }
                                        for finding in vulnerabilities
                                    ],
                                }
                            ]
                        ),
                        "ReportID": TEST_REPORT_IDS["vex"],
                    }
                ),
                encoding="utf-8",
            )

            completed = run_container_report_verifier(
                paths,
                expected_image_reference=image_reference,
                image_id="grafana",
                expected_dockerfile=expected_dockerfile,
                vex_document_path=paths["vex_document"],
                vex_adjudicated_path=paths["vex_adjudicated"],
            )
            self.assertEqual(completed.returncode, 0, completed.stderr)
            self.assertIn("2 VEX-fixed actionable vulnerabilities", completed.stdout)

            base_inventory = json.loads(paths["inventory"].read_text(encoding="utf-8"))
            base_actionable = json.loads(paths["actionable"].read_text(encoding="utf-8"))
            base_vex_report = json.loads(paths["vex_adjudicated"].read_text(encoding="utf-8"))
            base_document = paths["vex_document"].read_bytes()

            def verify_mutation(
                *,
                inventory: dict = base_inventory,
                actionable: dict = base_actionable,
                vex_report: dict = base_vex_report,
                misconfiguration_report: dict = misconfigurations,
                document: bytes = base_document,
                verifier_image_id: str = "grafana",
                include_document: bool = True,
                include_adjudicated: bool = True,
            ) -> subprocess.CompletedProcess[str]:
                paths["inventory"].write_text(json.dumps(inventory), encoding="utf-8")
                paths["actionable"].write_text(json.dumps(actionable), encoding="utf-8")
                paths["vex_adjudicated"].write_text(json.dumps(vex_report), encoding="utf-8")
                paths["misconfigurations"].write_text(
                    json.dumps(misconfiguration_report), encoding="utf-8"
                )
                paths["vex_document"].write_bytes(document)
                return run_container_report_verifier(
                    paths,
                    expected_image_reference=image_reference,
                    image_id=verifier_image_id,
                    expected_dockerfile=expected_dockerfile,
                    vex_document_path=(paths["vex_document"] if include_document else None),
                    vex_adjudicated_path=(
                        paths["vex_adjudicated"] if include_adjudicated else None
                    ),
                )

            missing_modified = copy.deepcopy(base_vex_report)
            missing_modified["Results"][0]["ExperimentalModifiedFindings"].pop()
            changed_raw = copy.deepcopy(base_actionable)
            changed_raw["Results"][0]["Vulnerabilities"][0]["FixedVersion"] = "attacker"
            changed_inventory = copy.deepcopy(base_inventory)
            changed_inventory["Results"][0]["Vulnerabilities"][0]["PkgIdentifier"]["PURL"] = (
                "pkg:golang/example.com/attacker@1"
            )
            extra_inventory = copy.deepcopy(base_inventory)
            extra_inventory_finding = copy.deepcopy(
                extra_inventory["Results"][0]["Vulnerabilities"][0]
            )
            extra_inventory_finding["VulnerabilityID"] = "CVE-2026-99999"
            extra_inventory["Results"][0]["Vulnerabilities"].append(extra_inventory_finding)
            wrong_source = copy.deepcopy(base_vex_report)
            wrong_source["Results"][0]["ExperimentalModifiedFindings"][0]["Source"] = (
                "config/unreviewed.openvex.json"
            )
            wrong_status = copy.deepcopy(base_vex_report)
            wrong_status["Results"][0]["ExperimentalModifiedFindings"][0]["Status"] = "not_affected"
            wrong_purl = copy.deepcopy(base_vex_report)
            wrong_purl["Results"][0]["ExperimentalModifiedFindings"][0]["Finding"]["PkgIdentifier"][
                "PURL"
            ] = "pkg:golang/example.com/attacker@1"
            residual = copy.deepcopy(base_vex_report)
            residual["Results"][0]["Vulnerabilities"] = [
                {
                    "VulnerabilityID": "CVE-2026-99999",
                    "PkgIdentifier": {"PURL": "pkg:golang/example.com/attacker@1"},
                }
            ]
            extra_raw = copy.deepcopy(base_actionable)
            extra_finding = copy.deepcopy(extra_raw["Results"][0]["Vulnerabilities"][0])
            extra_finding["VulnerabilityID"] = "CVE-2026-99999"
            extra_raw["Results"][0]["Vulnerabilities"].append(extra_finding)
            vex_package_drift = copy.deepcopy(base_vex_report)
            vex_package_drift["Results"][0]["Packages"][0]["Version"] = "v0.0.0-attacker"
            package_bearing_misconfiguration = copy.deepcopy(misconfigurations)
            package_bearing_misconfiguration["Results"].append(
                {
                    "Target": finding_result["Target"],
                    "Class": finding_result["Class"],
                    "Type": finding_result["Type"],
                    "Packages": finding_result["Packages"],
                }
            )
            wrong_misconfiguration_artifact = copy.deepcopy(misconfigurations)
            wrong_misconfiguration_artifact["ArtifactName"] = "attacker/Dockerfile"
            wrong_misconfiguration_target = copy.deepcopy(misconfigurations)
            wrong_misconfiguration_target["Results"][0]["Target"] = "attacker/Dockerfile"

            hostile_cases = (
                ("missing modified finding", {"vex_report": missing_modified}, "both exact"),
                (
                    "raw finding drift",
                    {"actionable": changed_raw},
                    "inventory differs from the actionable report",
                ),
                (
                    "inventory PURL drift",
                    {"inventory": changed_inventory},
                    "inventory differs from the actionable report",
                ),
                (
                    "inventory-only advisory",
                    {"inventory": extra_inventory},
                    "inventory differs from the actionable report",
                ),
                ("wrong VEX source", {"vex_report": wrong_source}, "malformed Trivy VEX"),
                ("wrong VEX status", {"vex_report": wrong_status}, "malformed Trivy VEX"),
                ("wrong package PURL", {"vex_report": wrong_purl}, "exact Tempo PURL"),
                ("residual finding", {"vex_report": residual}, "retains ordinary findings"),
                (
                    "VEX package drift",
                    {"vex_report": vex_package_drift},
                    "VEX-adjudicated package inventory differs",
                ),
                (
                    "package-bearing misconfiguration result",
                    {"misconfiguration_report": package_bearing_misconfiguration},
                    "exactly one Dockerfile result",
                ),
                (
                    "wrong misconfiguration artifact",
                    {"misconfiguration_report": wrong_misconfiguration_artifact},
                    "expected image reference",
                ),
                (
                    "wrong misconfiguration target",
                    {"misconfiguration_report": wrong_misconfiguration_target},
                    "Dockerfile",
                ),
                ("new raw advisory", {"actionable": extra_raw}, "absent from the inventory"),
                (
                    "mutated VEX document",
                    {"document": base_document.replace(b"Engram project", b"Attacker project")},
                    "SHA-256 lock",
                ),
                (
                    "wrong image",
                    {"verifier_image_id": "nats"},
                    "restricted to the repository-built Grafana",
                ),
                (
                    "missing adjudicated pair",
                    {"include_adjudicated": False},
                    "must be supplied together",
                ),
                (
                    "missing document pair",
                    {"include_document": False},
                    "must be supplied together",
                ),
            )
            for label, keyword_arguments, expected in hostile_cases:
                with self.subTest(hostile=label):
                    completed = verify_mutation(**keyword_arguments)
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn(expected, completed.stderr)

    def test_local_development_risk_acceptance_is_exact_and_expires_fail_closed(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            trivy_version = tomllib.load(handle)["security"]["trivy"]["version"]
        base_policy = json.loads(
            (ROOT / "config/container-vulnerability-policy.json").read_text(encoding="utf-8")
        )
        accepted_image = next(
            entry for entry in base_policy["image_inventory"] if entry["id"] == "minio"
        )
        expected_reference = accepted_image["compose_reference"]
        repository, digest = (
            expected_reference.removeprefix("docker.io/library/").split(":", 1)[0],
            expected_reference.rsplit("@", 1)[1],
        )
        repository_digest = f"{repository}@{digest}"
        advisory_ids = ["CVE-2026-10001", "CVE-2026-10002"]
        now = datetime.now(timezone.utc).replace(microsecond=0)

        def timestamp(value: datetime) -> str:
            return value.isoformat().replace("+00:00", "Z")

        acceptance = {
            "id": "synthetic-local-development-acceptance",
            "owner": "synthetic-security-owner",
            "reviewer": "synthetic-security-reviewer",
            "approved_at": timestamp(now - timedelta(days=1)),
            "expires_at": timestamp(now + timedelta(days=1)),
            "scope": "local-development-only",
            "production_or_release_allowed": False,
            "compensating_controls": [
                "Digest-bound images are reachable only through the local development stack."
            ],
            "removal_condition": "Remove when fixed upstream images are digest-pinned.",
            "images": [
                {
                    "id": "minio",
                    "source": "external",
                    "compose_reference": expected_reference,
                    "advisory_ids": advisory_ids,
                }
            ],
        }

        def policy_with(candidate: dict) -> dict:
            return {
                **base_policy,
                "schema_version": 4,
                "local_development_risk_acceptance": candidate,
            }

        metadata = complete_image_metadata(
            repo_digests=[repository_digest],
        )
        metadata["OS"] = {"Family": "alpine", "Name": "3.20.8"}
        synthetic_purl = "pkg:apk/alpine/synthetic-package@1.0?arch=aarch64&distro=3.20.8"
        synthetic_package = {
            "ID": "synthetic-package@1.0",
            "Name": "synthetic-package",
            "Version": "1.0",
            "Digest": "sha1:" + "a" * 40,
            "Identifier": {"PURL": synthetic_purl, "UID": "18b157406ef90a65"},
            "Licenses": ["MIT"],
            "Layer": {
                "Digest": "sha256:" + "c" * 64,
                "DiffID": TEST_DIFF_ID,
            },
        }

        def report(*, vulnerabilities: list[dict] | None = None) -> dict:
            results = []
            if vulnerabilities is not None:
                results = [
                    {
                        "Target": TEST_ARTIFACT_NAME,
                        "Class": "os-pkgs",
                        "Type": "alpine",
                        "Packages": [synthetic_package],
                        "Vulnerabilities": vulnerabilities,
                    }
                ]
            return {
                "SchemaVersion": 2,
                "ArtifactName": TEST_ARTIFACT_NAME,
                "ArtifactType": "container_image",
                "ArtifactID": TEST_IMAGE_ID,
                "Metadata": metadata,
                "Results": results,
                "CreatedAt": TEST_CREATED_AT,
                "Trivy": {"Version": trivy_version},
            }

        def vulnerabilities(ids: list[str]) -> list[dict]:
            return [
                {
                    "VulnerabilityID": advisory_id,
                    "PkgName": "synthetic-package",
                    "InstalledVersion": "1.0",
                    "FixedVersion": "1.1",
                    "Severity": "HIGH",
                }
                for advisory_id in ids
            ]

        accepted_findings = vulnerabilities(advisory_ids)
        sbom = cyclonedx_sbom(
            trivy_version=trivy_version,
            repo_digests=[repository_digest],
            components=[
                {
                    "bom-ref": "4d843a3d-382f-4ff0-a376-23f0c4fcb69f",
                    "type": "operating-system",
                    "name": "alpine",
                    "version": "3.20.8",
                    "properties": [
                        {"name": "aquasecurity:trivy:Class", "value": "os-pkgs"},
                        {"name": "aquasecurity:trivy:Type", "value": "alpine"},
                    ],
                },
                {
                    "bom-ref": synthetic_purl,
                    "type": "library",
                    "name": "synthetic-package",
                    "version": "1.0",
                    "purl": synthetic_purl,
                    "licenses": [{"license": {"id": "MIT"}}],
                    "hashes": [{"alg": "SHA-1", "content": "a" * 40}],
                    "properties": [
                        {"name": "aquasecurity:trivy:LayerDiffID", "value": TEST_DIFF_ID},
                        {
                            "name": "aquasecurity:trivy:LayerDigest",
                            "value": "sha256:" + "c" * 64,
                        },
                        {
                            "name": "aquasecurity:trivy:PkgID",
                            "value": "synthetic-package@1.0",
                        },
                        {"name": "aquasecurity:trivy:PkgType", "value": "alpine"},
                    ],
                },
            ],
        )
        sbom_root = sbom["metadata"]["component"]["bom-ref"]
        sbom_target = sbom["components"][0]["bom-ref"]
        sbom["dependencies"] = [
            {"ref": sbom_root, "dependsOn": [sbom_target]},
            {"ref": sbom_target, "dependsOn": [synthetic_purl]},
            {"ref": synthetic_purl, "dependsOn": []},
        ]

        with tempfile.TemporaryDirectory(prefix="engram-risk-acceptance-") as temporary:
            fixture_root = Path(temporary)
            paths = {
                name: fixture_root / f"{name}.json"
                for name in ("inventory", "actionable", "secrets", "sbom", "inspect")
            }
            paths["inventory"].write_text(
                json.dumps(
                    {
                        **report(vulnerabilities=accepted_findings),
                        "ReportID": TEST_REPORT_IDS["inventory"],
                    }
                ),
                encoding="utf-8",
            )
            paths["secrets"].write_text(
                json.dumps({**report(), "ReportID": TEST_REPORT_IDS["secrets"]}),
                encoding="utf-8",
            )
            paths["sbom"].write_text(json.dumps(sbom), encoding="utf-8")
            paths["inspect"].write_text(
                json.dumps(docker_inspect_payload(repo_digests=[repository_digest])),
                encoding="utf-8",
            )
            policy_path = fixture_root / "policy.json"

            def verify(
                candidate_acceptance: dict,
                observed_ids: list[str] = advisory_ids,
                *,
                reference: str = expected_reference,
            ) -> subprocess.CompletedProcess[str]:
                policy_path.write_text(
                    json.dumps(policy_with(candidate_acceptance)), encoding="utf-8"
                )
                paths["inventory"].write_text(
                    json.dumps(
                        {
                            **report(vulnerabilities=vulnerabilities(observed_ids)),
                            "ReportID": TEST_REPORT_IDS["inventory"],
                        }
                    ),
                    encoding="utf-8",
                )
                paths["actionable"].write_text(
                    json.dumps(
                        {
                            **report(vulnerabilities=vulnerabilities(observed_ids)),
                            "ReportID": TEST_REPORT_IDS["actionable"],
                        }
                    ),
                    encoding="utf-8",
                )
                return run_container_report_verifier(
                    paths,
                    image_source="external",
                    include_misconfigurations=False,
                    expected_image_reference=reference,
                    image_id="minio",
                    policy_path=policy_path,
                )

            completed = verify(acceptance)
            self.assertEqual(completed.returncode, 0, completed.stderr)
            self.assertIn("2 accepted local-development-only advisory IDs", completed.stdout)

            policy_path.write_text(json.dumps(base_policy), encoding="utf-8")
            completed = run_container_report_verifier(
                paths,
                image_source="external",
                include_misconfigurations=False,
                expected_image_reference=expected_reference,
                image_id="minio",
                policy_path=policy_path,
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("Actionable vulnerability report is not empty", completed.stderr)

            receipt_cases = (
                (
                    "future approval",
                    {
                        **acceptance,
                        "approved_at": timestamp(now + timedelta(hours=1)),
                        "expires_at": timestamp(now + timedelta(days=1)),
                    },
                    advisory_ids,
                    "not yet effective",
                ),
                (
                    "expired",
                    {**acceptance, "expires_at": timestamp(now - timedelta(seconds=1))},
                    advisory_ids,
                    "expired",
                ),
                (
                    "new advisory",
                    acceptance,
                    [*advisory_ids, "CVE-2026-99999"],
                    "unaccepted advisory IDs",
                ),
                (
                    "missing advisory",
                    acceptance,
                    advisory_ids[:-1],
                    "accepted advisory IDs missing",
                ),
            )
            for label, candidate, observed_ids, expected in receipt_cases:
                with self.subTest(receipt=label):
                    completed = verify(candidate, observed_ids)
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn(expected, completed.stderr)

            wrong_reference = expected_reference.replace(digest, "sha256:" + "0" * 64)
            wrong_digest_acceptance = {
                **acceptance,
                "images": [{**acceptance["images"][0], "compose_reference": wrong_reference}],
            }
            completed = verify(wrong_digest_acceptance)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("reference", completed.stderr)

            structure_cases = (
                (
                    "acceptance ID",
                    {**acceptance, "id": "synthetic acceptance"},
                    "ID is invalid",
                ),
                ("scope", {**acceptance, "scope": "production"}, "local-development-only"),
                (
                    "owner",
                    {key: value for key, value in acceptance.items() if key != "owner"},
                    "fields",
                ),
                (
                    "blank owner",
                    {**acceptance, "owner": ""},
                    "owner must be bounded non-empty text",
                ),
                (
                    "reviewer",
                    {key: value for key, value in acceptance.items() if key != "reviewer"},
                    "fields",
                ),
                (
                    "blank reviewer",
                    {**acceptance, "reviewer": ""},
                    "reviewer must be bounded non-empty text",
                ),
                (
                    "malformed approval",
                    {**acceptance, "approved_at": "2026-08-10"},
                    "approved_at must be an RFC3339 UTC timestamp",
                ),
                (
                    "malformed expiry",
                    {**acceptance, "expires_at": "2026-08-11T00:00:00+00:00"},
                    "expires_at must be an RFC3339 UTC timestamp",
                ),
                (
                    "non-forward expiry",
                    {
                        **acceptance,
                        "expires_at": acceptance["approved_at"],
                    },
                    "expire after approval",
                ),
                (
                    "production or release",
                    {**acceptance, "production_or_release_allowed": True},
                    "forbid production",
                ),
                (
                    "empty controls",
                    {**acceptance, "compensating_controls": []},
                    "compensating controls",
                ),
                (
                    "duplicate controls",
                    {
                        **acceptance,
                        "compensating_controls": [
                            acceptance["compensating_controls"][0],
                            acceptance["compensating_controls"][0],
                        ],
                    },
                    "compensating controls",
                ),
                (
                    "empty removal condition",
                    {**acceptance, "removal_condition": ""},
                    "removal condition",
                ),
                (
                    "empty images",
                    {**acceptance, "images": []},
                    "at least one external image",
                ),
                (
                    "image schema",
                    {
                        **acceptance,
                        "images": [{**acceptance["images"][0], "unexpected": True}],
                    },
                    "exact schema",
                ),
                (
                    "unknown image",
                    {
                        **acceptance,
                        "images": [{**acceptance["images"][0], "id": "unknown"}],
                    },
                    "absent from the inventory",
                ),
                (
                    "source drift",
                    {
                        **acceptance,
                        "images": [{**acceptance["images"][0], "source": "repository-build"}],
                    },
                    "must be external",
                ),
                (
                    "duplicate image ID",
                    {
                        **acceptance,
                        "images": [acceptance["images"][0], acceptance["images"][0]],
                    },
                    "valid and unique",
                ),
                (
                    "wildcard",
                    {
                        **acceptance,
                        "images": [{**acceptance["images"][0], "advisory_ids": ["*"]}],
                    },
                    "advisory",
                ),
                (
                    "empty advisory IDs",
                    {
                        **acceptance,
                        "images": [{**acceptance["images"][0], "advisory_ids": []}],
                    },
                    "advisory IDs",
                ),
                (
                    "unsorted advisory IDs",
                    {
                        **acceptance,
                        "images": [
                            {
                                **acceptance["images"][0],
                                "advisory_ids": list(reversed(advisory_ids)),
                            }
                        ],
                    },
                    "sorted",
                ),
                (
                    "duplicate advisory IDs",
                    {
                        **acceptance,
                        "images": [
                            {
                                **acceptance["images"][0],
                                "advisory_ids": [advisory_ids[0], advisory_ids[0]],
                            }
                        ],
                    },
                    "unique",
                ),
                (
                    "overlong",
                    {**acceptance, "expires_at": timestamp(now + timedelta(days=32))},
                    "31 days",
                ),
            )
            for label, candidate, expected in structure_cases:
                with self.subTest(policy=label):
                    completed = verify(candidate)
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn(expected, completed.stderr)

            invalid_advisory_ids = (
                "CVE-2026",
                "GHSA-AAAA",
                "GHSA-69FQ-XP46-6X23",
                "FAKE-ID",
                "OSV-2026-1001",
            )
            for invalid_advisory_id in invalid_advisory_ids:
                with self.subTest(invalid_advisory_id=invalid_advisory_id):
                    candidate = {
                        **acceptance,
                        "images": [
                            {
                                **acceptance["images"][0],
                                "advisory_ids": [invalid_advisory_id],
                            }
                        ],
                    }
                    completed = verify(candidate, [invalid_advisory_id])
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn("public identifiers", completed.stderr)

            supported_public_advisory_ids = (
                "CVE-2026-10001",
                "GHSA-69fq-xp46-6x23",
            )
            for supported_advisory_id in supported_public_advisory_ids:
                with self.subTest(supported_advisory_id=supported_advisory_id):
                    candidate = {
                        **acceptance,
                        "images": [
                            {
                                **acceptance["images"][0],
                                "advisory_ids": [supported_advisory_id],
                            }
                        ],
                    }
                    completed = verify(candidate, [supported_advisory_id])
                    self.assertEqual(completed.returncode, 0, completed.stderr)

    def test_classic_daemon_local_sbom_binds_config_id_without_a_purl(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            trivy_version = tomllib.load(handle)["security"]["trivy"]["version"]
        metadata = complete_image_metadata(repo_digests=[])
        image_report = {
            "SchemaVersion": 2,
            "ArtifactName": TEST_ARTIFACT_NAME,
            "ArtifactType": "container_image",
            "ArtifactID": TEST_IMAGE_ID,
            "Metadata": metadata,
            "Results": [],
            "CreatedAt": TEST_CREATED_AT,
            "Trivy": {"Version": trivy_version},
        }
        misconfigurations = {
            **image_report,
            "ArtifactName": "Dockerfile",
            "ArtifactType": "filesystem",
            "ArtifactID": "",
            "Metadata": {},
            "ReportID": "019fcfc4-69aa-7318-9196-4995748389f9",
            "Results": [
                {
                    "Target": "Dockerfile",
                    "Class": "config",
                    "Type": "dockerfile",
                    "MisconfSummary": {"Successes": 1, "Failures": 0},
                }
            ],
        }
        classic_sbom = cyclonedx_sbom(
            trivy_version=trivy_version,
            repo_digests=[],
        )

        with tempfile.TemporaryDirectory(prefix="engram-classic-daemon-sbom-") as temporary:
            root = Path(temporary)
            paths = {
                name: root / f"{name}.json"
                for name in (
                    "inventory",
                    "actionable",
                    "secrets",
                    "misconfigurations",
                    "sbom",
                    "inspect",
                )
            }
            for name in ("inventory", "actionable", "secrets"):
                paths[name].write_text(
                    json.dumps({**image_report, "ReportID": TEST_REPORT_IDS[name]}),
                    encoding="utf-8",
                )
            paths["misconfigurations"].write_text(json.dumps(misconfigurations), encoding="utf-8")
            paths["inspect"].write_text(
                json.dumps(docker_inspect_payload(repo_digests=[])), encoding="utf-8"
            )

            def verify(sbom: dict) -> subprocess.CompletedProcess[str]:
                paths["sbom"].write_text(json.dumps(sbom), encoding="utf-8")
                return run_container_report_verifier(
                    paths,
                    image_source="repository-build",
                )

            completed = verify(classic_sbom)
            self.assertEqual(completed.returncode, 0, completed.stderr)

            unexpected_purl = json.loads(json.dumps(classic_sbom))
            unexpected_purl["metadata"]["component"]["purl"] = "pkg:oci/test@" + TEST_IMAGE_ID
            completed = verify(unexpected_purl)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("omit its OCI purl", completed.stderr)

            malformed_root_reference = json.loads(json.dumps(classic_sbom))
            malformed_root_reference["metadata"]["component"]["bom-ref"] = TEST_IMAGE_ID
            completed = verify(malformed_root_reference)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("local-image root UUID", completed.stderr)

            forged_repository_digest = json.loads(json.dumps(classic_sbom))
            forged_repository_digest["metadata"]["component"]["properties"].append(
                {
                    "name": "aquasecurity:trivy:RepoDigest",
                    "value": TEST_EXTERNAL_REPO_DIGEST,
                }
            )
            completed = verify(forged_repository_digest)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("root repository digests", completed.stderr)

    def test_daemon_layer_identity_is_portable_and_independently_bound(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            trivy_version = tomllib.load(handle)["security"]["trivy"]["version"]
        inspected_diff_ids = [
            TEST_DIFF_ID,
            "sha256:" + "d" * 64,
            "sha256:" + "e" * 64,
        ]

        with tempfile.TemporaryDirectory(prefix="engram-daemon-image-identity-") as temporary:
            root = Path(temporary)
            paths = {
                name: root / f"{name}.json"
                for name in ("inventory", "actionable", "secrets", "sbom", "inspect")
            }

            def write_receipts(diff_ids: list[str], *, include_layer_digests: bool = True) -> None:
                metadata = complete_image_metadata(
                    diff_ids=diff_ids,
                    include_layer_digests=include_layer_digests,
                )
                report = {
                    "SchemaVersion": 2,
                    "ArtifactName": TEST_ARTIFACT_NAME,
                    "ArtifactType": "container_image",
                    "ArtifactID": TEST_IMAGE_ID,
                    "Metadata": metadata,
                    "Results": [],
                    "CreatedAt": TEST_CREATED_AT,
                    "Trivy": {"Version": trivy_version},
                }
                for name in ("inventory", "actionable", "secrets"):
                    paths[name].write_text(
                        json.dumps({**report, "ReportID": TEST_REPORT_IDS[name]}),
                        encoding="utf-8",
                    )
                paths["sbom"].write_text(
                    json.dumps(cyclonedx_sbom(trivy_version=trivy_version, diff_ids=diff_ids)),
                    encoding="utf-8",
                )

            def verify() -> subprocess.CompletedProcess[str]:
                return run_container_report_verifier(
                    paths,
                    image_source="external",
                    include_misconfigurations=False,
                )

            paths["inspect"].write_text(
                json.dumps(docker_inspect_payload(diff_ids=inspected_diff_ids)),
                encoding="utf-8",
            )
            write_receipts(inspected_diff_ids, include_layer_digests=False)
            completed = verify()
            self.assertEqual(completed.returncode, 0, completed.stderr)

            valid_inspect = docker_inspect_payload(diff_ids=inspected_diff_ids)
            missing_repo_digests = json.loads(json.dumps(valid_inspect))
            missing_repo_digests[0].pop("RepoDigests")
            external_digest_mutations = (
                ("missing", missing_repo_digests, "no repository digests"),
                (
                    "empty",
                    docker_inspect_payload(
                        diff_ids=inspected_diff_ids,
                        repo_digests=[],
                    ),
                    "no repository digests",
                ),
                (
                    "forged",
                    docker_inspect_payload(
                        diff_ids=inspected_diff_ids,
                        repo_digests=["engram-security-test@sha256:"],
                    ),
                    "malformed digest",
                ),
                (
                    "mismatched",
                    docker_inspect_payload(
                        diff_ids=inspected_diff_ids,
                        repo_digests=["engram-security-test@sha256:" + "0" * 64],
                    ),
                    "policy-bound repository digest",
                ),
            )
            for label, payload, expected in external_digest_mutations:
                with self.subTest(external_repo_digest=label):
                    paths["inspect"].write_text(json.dumps(payload), encoding="utf-8")
                    completed = verify()
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn(expected, completed.stderr)

            paths["inspect"].write_text(json.dumps(valid_inspect), encoding="utf-8")
            divergent_repo_digest = "engram-security-test@sha256:" + "0" * 64
            for name in ("inventory", "actionable", "secrets"):
                report = json.loads(paths[name].read_text(encoding="utf-8"))
                report["Metadata"]["RepoDigests"] = [divergent_repo_digest]
                paths[name].write_text(json.dumps(report), encoding="utf-8")
            completed = verify()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("do not match inspected RepoDigests", completed.stderr)

            write_receipts(inspected_diff_ids, include_layer_digests=False)

            inventory = json.loads(paths["inventory"].read_text(encoding="utf-8"))
            inventory["Metadata"]["Layers"][0]["Digest"] = "sha256:"
            paths["inventory"].write_text(json.dumps(inventory), encoding="utf-8")
            completed = verify()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("malformed digest", completed.stderr)

            hostile_diff_ids = {
                "forged": ["sha256:" + "f" * 64, *inspected_diff_ids[1:]],
                "reordered": list(reversed(inspected_diff_ids)),
                "dropped": inspected_diff_ids[:-1],
            }
            for label, diff_ids in hostile_diff_ids.items():
                with self.subTest(layer_identity=label):
                    write_receipts(diff_ids)
                    completed = verify()
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn("inspected root filesystem diff IDs", completed.stderr)

            write_receipts(inspected_diff_ids)
            paths["inspect"].write_text(
                json.dumps(
                    docker_inspect_payload(
                        image_id="sha256:" + "0" * 64,
                        diff_ids=inspected_diff_ids,
                    )
                ),
                encoding="utf-8",
            )
            for name in ("inventory", "actionable", "secrets"):
                report = json.loads(paths[name].read_text(encoding="utf-8"))
                report["ArtifactName"] = "sha256:" + "0" * 64
                paths[name].write_text(json.dumps(report), encoding="utf-8")
            completed = verify()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("inspected local image ID", completed.stderr)

            write_receipts(inspected_diff_ids)

            malformed_inspect = (
                ("not a list", {}, "exactly one image object"),
                ("multiple images", [{}, {}], "exactly one image object"),
                (
                    "bad image ID",
                    docker_inspect_payload(image_id="sha256:", diff_ids=inspected_diff_ids),
                    "immutable image ID",
                ),
                (
                    "bad rootfs type",
                    [
                        {
                            "Id": TEST_IMAGE_ID,
                            "RootFS": {"Type": "host", "Layers": inspected_diff_ids},
                        }
                    ],
                    "root filesystem",
                ),
                (
                    "empty diff IDs",
                    docker_inspect_payload(diff_ids=[]),
                    "layer diff IDs",
                ),
            )
            for label, payload, expected in malformed_inspect:
                with self.subTest(inspect_evidence=label):
                    paths["inspect"].write_text(json.dumps(payload), encoding="utf-8")
                    completed = verify()
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn(expected, completed.stderr)

            paths["inspect"].unlink()
            completed = verify()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("cannot read", completed.stderr)

            paths["inspect"].write_text(
                json.dumps(docker_inspect_payload(diff_ids=inspected_diff_ids)),
                encoding="utf-8",
            )
            completed = run_container_report_verifier(
                paths,
                image_source="external",
                include_misconfigurations=False,
                include_image_inspect=False,
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("--image-inspect", completed.stderr)

            write_receipts(inspected_diff_ids)
            actionable = json.loads(paths["actionable"].read_text(encoding="utf-8"))
            actionable["Metadata"] = complete_image_metadata(
                diff_ids=["sha256:" + "f" * 64, *inspected_diff_ids[1:]]
            )
            paths["actionable"].write_text(json.dumps(actionable), encoding="utf-8")
            completed = verify()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("different immutable image metadata", completed.stderr)

            write_receipts(inspected_diff_ids)
            reordered_sbom = cyclonedx_sbom(
                trivy_version=trivy_version,
                diff_ids=inspected_diff_ids,
            )
            properties = reordered_sbom["metadata"]["component"]["properties"]
            diff_id_properties = [
                item for item in properties if item["name"] == "aquasecurity:trivy:DiffID"
            ]
            other_properties = [
                item for item in properties if item["name"] != "aquasecurity:trivy:DiffID"
            ]
            reordered_sbom["metadata"]["component"]["properties"] = [
                *reversed(diff_id_properties),
                *other_properties,
            ]
            paths["sbom"].write_text(json.dumps(reordered_sbom), encoding="utf-8")
            completed = verify()
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("root diff IDs", completed.stderr)

    def test_medium_secret_report_cannot_masquerade_as_clean(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            trivy_version = tomllib.load(handle)["security"]["trivy"]["version"]
        image_id = TEST_IMAGE_ID
        base_report = {
            "SchemaVersion": 2,
            "ArtifactName": TEST_ARTIFACT_NAME,
            "ArtifactType": "container_image",
            "ArtifactID": image_id,
            "Metadata": complete_image_metadata(image_id),
            "Results": [],
            "ReportID": TEST_REPORT_ID,
            "CreatedAt": TEST_CREATED_AT,
            "Trivy": {"Version": trivy_version},
        }
        secret_report = {
            **base_report,
            "Results": [
                {
                    "Target": "app/config",
                    "Class": "secret",
                    "Type": "secret",
                    "Secrets": [
                        {
                            "RuleID": "slack-web-hook",
                            "Category": "Slack",
                            "Severity": "MEDIUM",
                            "Title": "Slack Webhook",
                        }
                    ],
                }
            ],
        }
        misconfigurations = {
            **base_report,
            "ArtifactName": "Dockerfile",
            "ArtifactType": "filesystem",
            "ArtifactID": "",
            "Metadata": {},
            "Results": [
                {
                    "Target": "Dockerfile",
                    "Class": "config",
                    "Type": "dockerfile",
                    "MisconfSummary": {"Successes": 1, "Failures": 0},
                }
            ],
        }
        sbom = cyclonedx_sbom(
            image_id=image_id,
            trivy_version=trivy_version,
        )
        with tempfile.TemporaryDirectory(prefix="engram-medium-secret-report-") as temporary:
            root = Path(temporary)
            paths = {}
            for name, payload in {
                "inventory": base_report,
                "actionable": base_report,
                "secrets": base_report,
                "misconfigurations": misconfigurations,
                "sbom": sbom,
            }.items():
                paths[name] = root / f"{name}.json"
                if name in TEST_REPORT_IDS:
                    payload = {**payload, "ReportID": TEST_REPORT_IDS[name]}
                paths[name].write_text(json.dumps(payload), encoding="utf-8")
            paths["inspect"] = root / "inspect.json"
            paths["inspect"].write_text(json.dumps(docker_inspect_payload()), encoding="utf-8")

            completed = run_container_report_verifier(
                paths, image_source="external", include_misconfigurations=False
            )
            self.assertEqual(completed.returncode, 0, completed.stderr)
            self.assertIn("external image", completed.stdout)

            no_results = {key: value for key, value in base_report.items() if key != "Results"}
            incomplete_no_results = {
                **no_results,
                "Metadata": {"ImageID": image_id},
            }
            for name in ("inventory", "actionable", "secrets"):
                paths[name].write_text(
                    json.dumps({**incomplete_no_results, "ReportID": TEST_REPORT_IDS[name]}),
                    encoding="utf-8",
                )
            completed = run_container_report_verifier(
                paths, image_source="external", include_misconfigurations=False
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("metadata reference", completed.stderr)

            zero_package_report = {
                **no_results,
                "Metadata": complete_image_metadata(image_id),
            }
            for name in ("inventory", "actionable", "secrets"):
                paths[name].write_text(
                    json.dumps({**zero_package_report, "ReportID": TEST_REPORT_IDS[name]}),
                    encoding="utf-8",
                )
            paths["sbom"].write_text(
                json.dumps(cyclonedx_sbom(trivy_version=trivy_version)), encoding="utf-8"
            )
            completed = run_container_report_verifier(
                paths, image_source="external", include_misconfigurations=False
            )
            self.assertEqual(completed.returncode, 0, completed.stderr)
            self.assertIn("0 SBOM components", completed.stdout)

            for name in ("inventory", "actionable", "secrets"):
                paths[name].write_text(
                    json.dumps({**base_report, "ReportID": TEST_REPORT_IDS[name]}),
                    encoding="utf-8",
                )
            paths["sbom"].write_text(json.dumps(sbom), encoding="utf-8")
            completed = run_container_report_verifier(
                paths, image_source="repository-build", include_misconfigurations=False
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("has no Dockerfile misconfiguration report", completed.stderr)
            for name in ("inventory", "actionable", "secrets"):
                paths[name].write_text(
                    json.dumps(
                        {
                            **base_report,
                            "ArtifactName": "attacker/stale:latest",
                            "ReportID": TEST_REPORT_IDS[name],
                        }
                    ),
                    encoding="utf-8",
                )
            completed = run_container_report_verifier(
                paths,
                image_source="external",
                include_misconfigurations=False,
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("expected image reference", completed.stderr)

            for name in ("inventory", "actionable"):
                paths[name].write_text(
                    json.dumps({**base_report, "ReportID": TEST_REPORT_IDS[name]}),
                    encoding="utf-8",
                )
            paths["secrets"].write_text(
                json.dumps({**secret_report, "ReportID": TEST_REPORT_IDS["secrets"]}),
                encoding="utf-8",
            )
            completed = run_container_report_verifier(paths)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("All-severity secret report is not empty", completed.stderr)

            malformed_reports = {
                "empty object result": {**base_report, "Results": [{}]},
                "identity-only result": {
                    **base_report,
                    "Results": [
                        {
                            "Target": TEST_ARTIFACT_NAME,
                            "Class": "os-pkgs",
                            "Type": "linux",
                        }
                    ],
                },
                "empty nested package": {
                    **base_report,
                    "Results": [
                        {
                            "Target": TEST_ARTIFACT_NAME,
                            "Class": "os-pkgs",
                            "Type": "linux",
                            "Packages": [{}],
                        }
                    ],
                },
                "object instead of list": {
                    **base_report,
                    "Results": [{"Secrets": {"RuleID": "slack-web-hook"}}],
                },
                "non-object result": {**base_report, "Results": ["not-an-object"]},
                "non-object finding": {
                    **base_report,
                    "Results": [{"Secrets": ["not-an-object"]}],
                },
            }
            for label, malformed in malformed_reports.items():
                with self.subTest(label=label):
                    paths["secrets"].write_text(
                        json.dumps({**malformed, "ReportID": TEST_REPORT_IDS["secrets"]}),
                        encoding="utf-8",
                    )
                    completed = run_container_report_verifier(paths)
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn("failed closed", completed.stderr)

            truncated = {
                **base_report,
                "ArtifactID": "sha256:",
                "Metadata": {"ImageID": "sha256:"},
            }
            for name in ("inventory", "actionable", "secrets"):
                paths[name].write_text(
                    json.dumps({**truncated, "ReportID": TEST_REPORT_IDS[name]}),
                    encoding="utf-8",
                )
            completed = run_container_report_verifier(paths)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("immutable artifact ID", completed.stderr)

    def test_secret_fixture_is_rejected_and_redacted(self) -> None:
        with tempfile.TemporaryDirectory(prefix="engram-secret-fixture-") as temporary:
            fixture = Path(temporary) / "candidate.txt"
            fixture.write_text("token=" + "ghp_" + "S" * 40 + "\n", encoding="utf-8")
            completed = subprocess.run(
                ["python3", "scripts/check_secrets.py", str(fixture)],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("github-token", completed.stderr)
        self.assertNotIn("ghp_", completed.stderr)

    def test_dependency_fixture_cannot_be_mistaken_for_a_real_lock(self) -> None:
        fixture = ROOT / "tests/fixtures/security/vulnerable-requirements.txt.fixture"
        self.assertEqual(fixture.read_text().splitlines()[-1], "urllib3==1.24.1")
        self.assertFalse((fixture.parent / "requirements.txt").exists())

    def test_vendored_mcap_removes_runtime_paste_without_narrowing_features(self) -> None:
        vendor_root = ROOT / "third_party/mcap"
        archive_path = vendor_root / "upstream/mcap-0.25.0.crate"
        manifest = tomllib.loads((vendor_root / "Cargo.toml").read_text())
        provenance = tomllib.loads((vendor_root / "ENGRAM-PROVENANCE.toml").read_text())
        upstream = provenance["upstream"]
        patch = provenance["engram_patch"]

        self.assertEqual(manifest["package"]["name"], "mcap")
        self.assertEqual(manifest["package"]["version"], "0.25.0")
        self.assertNotIn("paste", manifest["dependencies"])
        self.assertEqual(manifest["dev-dependencies"]["paste"]["version"], "1.0")
        self.assertEqual(manifest["features"]["default"], ["zstd", "lz4"])
        self.assertEqual(manifest["features"]["zstd"], ["dep:zstd"])
        self.assertEqual(manifest["features"]["lz4"], ["dep:lz4"])
        self.assertEqual(
            upstream["archive_sha256"],
            "b215e79631de2a19ed76fda13cd52950c3057b487a2f41d9dc85c4079b969c40",
        )
        self.assertEqual(
            hashlib.sha256(archive_path.read_bytes()).hexdigest(),
            upstream["archive_sha256"],
        )
        self.assertEqual(upstream["license"], "MIT")
        self.assertEqual(
            hashlib.sha256((vendor_root / "LICENSE").read_bytes()).hexdigest(),
            upstream["license_sha256"],
        )

        archive_files: dict[str, bytes] = {}
        with tarfile.open(archive_path, mode="r:gz") as archive:
            for member in archive.getmembers():
                self.assertTrue(member.isfile())
                member_path = PurePosixPath(member.name)
                self.assertFalse(member_path.is_absolute())
                self.assertNotIn("..", member_path.parts)
                self.assertEqual(member_path.parts[0], "mcap-0.25.0")
                relative = PurePosixPath(*member_path.parts[1:]).as_posix()
                extracted = archive.extractfile(member)
                self.assertIsNotNone(extracted)
                archive_files[relative] = extracted.read()

        vcs_info = json.loads(archive_files[".cargo_vcs_info.json"])
        self.assertEqual(vcs_info["git"]["sha1"], upstream["release_commit"])
        self.assertEqual(vcs_info["path_in_vcs"], upstream["path_in_vcs"])

        patched_files = set(patch["files"])
        omitted_files = set(patch["omitted_archive_members"])
        added_files = set(patch["tree_additions"])
        self.assertEqual(patched_files, {"Cargo.toml", "Cargo.toml.orig"})
        self.assertEqual(omitted_files, {".cargo_vcs_info.json", "Cargo.lock"})
        self.assertEqual(
            {
                path.relative_to(vendor_root).as_posix()
                for path in vendor_root.rglob("*")
                if path.is_file()
            },
            (set(archive_files) - omitted_files) | added_files,
        )
        for relative, original_bytes in archive_files.items():
            if relative in patched_files | omitted_files:
                continue
            with self.subTest(upstream_file=relative):
                self.assertEqual((vendor_root / relative).read_bytes(), original_bytes)

        for relative in patched_files:
            with self.subTest(patched_manifest=relative):
                expected = copy.deepcopy(tomllib.loads(archive_files[relative].decode()))
                paste = expected["dependencies"].pop("paste")
                expected["dev-dependencies"]["paste"] = paste
                self.assertEqual(tomllib.loads((vendor_root / relative).read_text()), expected)

        required_tracking = {
            "repository_url",
            "pinned_release",
            "security_contact",
            "update_cadence",
            "data_format_compatibility",
            "dependency_status",
            "replacement_interface",
            "known_operational_risks",
        }
        tracking = provenance["tracking"]
        self.assertEqual(required_tracking - tracking.keys(), set())
        self.assertEqual(tracking["dependency_status"], "required")
        for key in required_tracking:
            self.assertTrue(tracking[key])

        workspace = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]
        self.assertIn("third_party/mcap", workspace["exclude"])

        for relative_manifest in (
            "adapters/mcap/Cargo.toml",
            "crates/engram-cli/Cargo.toml",
        ):
            with self.subTest(manifest=relative_manifest):
                consumer = tomllib.loads((ROOT / relative_manifest).read_text())
                dependency = consumer["dependencies"]["mcap"]
                self.assertEqual(dependency["version"], "=0.25.0")
                self.assertEqual(dependency["path"], "../../third_party/mcap")
                self.assertTrue(dependency.get("default-features", True))
                self.assertNotIn("features", dependency)

        for relative_lock in ("Cargo.lock", "services/hub/fuzz/Cargo.lock"):
            with self.subTest(lock=relative_lock):
                packages = tomllib.loads((ROOT / relative_lock).read_text())["package"]
                self.assertFalse(any(package["name"] == "paste" for package in packages))
                locked_mcap = [package for package in packages if package["name"] == "mcap"]
                self.assertEqual(len(locked_mcap), 1)
                self.assertEqual(locked_mcap[0]["version"], "0.25.0")
                self.assertNotIn("source", locked_mcap[0])
                self.assertNotIn("checksum", locked_mcap[0])
                self.assertNotIn("paste", locked_mcap[0]["dependencies"])

    def test_threat_model_covers_required_boundaries(self) -> None:
        threat_model = (ROOT / "docs/security/threat-model.md").read_text().lower()
        required = (
            "prompt injection",
            "event forgery",
            "model compromise",
            "tenant or site escape",
            "unsafe authorization",
            "compromised robot",
            "validator/plugin",
            "evidence source",
            "user or nearby person",
        )
        for phrase in required:
            with self.subTest(phrase=phrase):
                self.assertIn(phrase, threat_model)


if __name__ == "__main__":
    unittest.main()
