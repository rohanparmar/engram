#!/usr/bin/env python3
"""Static and hostile checks for the M0-011 security baseline."""

from __future__ import annotations

import json
import os
from pathlib import Path
import platform
import subprocess
import tempfile
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[1]
PLATFORMS = {"darwin_amd64", "darwin_arm64", "linux_amd64", "linux_arm64"}
TEST_IMAGE_ID = "sha256:" + "a" * 64
TEST_ARTIFACT_NAME = "engram-security-test:local"


def trivy_command(script: str, output_name: str) -> str:
    output = f'--output "$container_report_dir/{output_name}"'
    output_offset = script.index(output)
    start = max(
        script.rfind("  run_tool trivy image \\\n", 0, output_offset),
        script.rfind("  run_tool trivy config \\\n", 0, output_offset),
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
    if not command.startswith("  run_tool trivy image \\\n"):
        raise ValueError(f"Trivy command for {output_name} is not an image scan")
    if '    "$image"' not in command:
        raise ValueError(f"Trivy image command for {output_name} has no image target")
    return command


def container_scan_contract_failures(script: str) -> list[str]:
    failures: list[str] = []
    try:
        actionable = trivy_image_command(script, "$slug-actionable-vulnerabilities.json")
        secrets = trivy_image_command(script, "$slug-secret-findings.json")
    except ValueError as error:
        return [str(error)]

    for output_name in (
        "$slug-vulnerability-inventory.json",
        "$slug-actionable-vulnerabilities.json",
        "$slug-secret-findings.json",
        "$slug-misconfigurations.json",
        "$slug-image.cdx.json",
    ):
        try:
            command = trivy_command(script, output_name)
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

    for required in (
        "--scanners vuln",
        "--severity HIGH,CRITICAL",
        "--ignore-unfixed",
        "--exit-code 1",
        '"$@"',
    ):
        if required not in actionable:
            failures.append(f"actionable vulnerability command lacks {required}")
    if "--scanners vuln,secret" in actionable:
        failures.append("actionable vulnerability command also scans secrets")

    for required in (
        "--scanners secret",
        "--severity UNKNOWN,LOW,MEDIUM,HIGH,CRITICAL",
        "--config /dev/null",
        "--secret-config config/trivy-secret.yaml",
        "--exit-code 1",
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
    expected_artifact_name: str = TEST_ARTIFACT_NAME,
    expected_image_id: str = TEST_IMAGE_ID,
) -> subprocess.CompletedProcess[str]:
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
        "--expected-artifact-name",
        expected_artifact_name,
        "--expected-image-id",
        expected_image_id,
    ]
    if include_misconfigurations:
        command.extend(("--misconfigurations", str(paths["misconfigurations"])))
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
        self.assertEqual(policy["schema_version"], 2)
        self.assertTrue(policy["fail_when_vendor_fix_is_available"])
        self.assertEqual(policy["unfixed_behavior"], "report-and-track")
        self.assertTrue(policy["secret_findings_fail"])
        self.assertEqual(policy["secret_severity_scope"], "all")
        self.assertTrue(policy["high_or_critical_misconfigurations_fail"])
        self.assertTrue(policy["inline_ignore_comments_forbidden"])
        self.assertEqual(
            policy["image_inventory"],
            [
                {
                    "id": "database",
                    "source": "repository-build",
                    "compose_reference": "${ENGRAM_DATABASE_IMAGE:-engram-db:m0-008-local}",
                    "dockerfile": "db/container/Dockerfile",
                    "build_context": "db/container",
                    "runtime_profile": "database",
                },
                {
                    "id": "migrator",
                    "source": "repository-build",
                    "compose_reference": (
                        "${ENGRAM_DATABASE_MIGRATOR_IMAGE:-engram-db-migrator:m0-008-local}"
                    ),
                    "dockerfile": "deploy/compose/migrator/Dockerfile",
                    "build_context": ".",
                    "runtime_profile": "migrator",
                },
                {
                    "id": "otel",
                    "source": "repository-build",
                    "compose_reference": (
                        "${ENGRAM_OTEL_IMAGE:-engram-otel-collector:m0-008-local}"
                    ),
                    "dockerfile": "deploy/compose/otel/Dockerfile",
                    "build_context": "deploy/compose/otel",
                    "runtime_profile": "otel",
                },
                {
                    "id": "nats",
                    "source": "external",
                    "compose_reference": (
                        "docker.io/library/nats:2.14.4-alpine@sha256:"
                        "f2123f533c2b0cada0a5c5ec434fb2b8cfe1cf220215ef9d7517e1372917ad66"
                    ),
                },
                {
                    "id": "busybox",
                    "source": "external",
                    "compose_reference": (
                        "docker.io/library/busybox:1.37.0-uclibc@sha256:"
                        "8d7b1636e974e0adfd8d945955fca609304f0a56c18799dfd032d6e661382d84"
                    ),
                },
                {
                    "id": "minio",
                    "source": "external",
                    "compose_reference": (
                        "docker.io/alpine/minio:RELEASE.2025-10-15T17-29-55Z@sha256:"
                        "cf23643a6cf9ce159c57643ceb88279e431262282428c9e0bf3a7ef1a97e84b4"
                    ),
                },
                {
                    "id": "temporal-admin-tools",
                    "source": "external",
                    "compose_reference": (
                        "docker.io/temporalio/admin-tools:1.31.2@sha256:"
                        "dbc5fcd6ee8f0f4d808bf765af9a87dea9d8a283abfdcfbd2fc148496ba66107"
                    ),
                },
                {
                    "id": "temporal-server",
                    "source": "external",
                    "compose_reference": (
                        "docker.io/temporalio/server:1.31.2@sha256:"
                        "b5ecdb8282bededae2a10c36e8d862e27d0bc2d247fc73c5416025997ab4a1da"
                    ),
                },
                {
                    "id": "prometheus",
                    "source": "external",
                    "compose_reference": (
                        "docker.io/prom/prometheus:v3.13.1-distroless@sha256:"
                        "214f8427c8fba80c327bb94a75feb802ae12f2d6ca30812aa6e7d22f09bbea80"
                    ),
                },
                {
                    "id": "grafana",
                    "source": "external",
                    "compose_reference": (
                        "docker.io/grafana/grafana:13.1.2@sha256:"
                        "d177053ab62253815f130d81504f77063baf5fd4ca93299d6048453bd31e047a"
                    ),
                },
            ],
        )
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
        self.assertIn('verify_container_runtime.py --image "$image" --profile', security_script)
        self.assertIn('docker build --load --pull --platform "$platform"', security_script)
        self.assertIn('docker pull --platform "$platform" "$reference"', security_script)
        self.assertIn("verify_container_image_inventory.py --emit-tsv", security_script)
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
        }
        for label, mutated in hostile_mutations.items():
            with self.subTest(label=label):
                self.assertTrue(container_scan_contract_failures(mutated))

    def test_every_product_dockerfile_is_in_the_explicit_scan_inventory(self) -> None:
        completed = subprocess.run(
            ["git", "ls-files", "*Dockerfile"],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
        )
        product_dockerfiles = {
            path
            for path in completed.stdout.splitlines()
            if path and not path.startswith(".devcontainer/")
        }
        policy = json.loads((ROOT / "config/container-vulnerability-policy.json").read_text())
        repository_entries = [
            entry for entry in policy["image_inventory"] if entry["source"] == "repository-build"
        ]
        policy_dockerfiles = {entry["dockerfile"] for entry in repository_entries}
        self.assertEqual(product_dockerfiles, policy_dockerfiles)
        security_script = (ROOT / "scripts/security.sh").read_text()
        self.assertIn(
            'build_security_image "$image" "$dockerfile" "$build_context" "$platform"',
            security_script,
        )
        self.assertIn(
            'verify_container_runtime.py --image "$image" --profile "$profile"',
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
                "nats",
                "busybox",
                "minio",
                "temporal-admin-tools",
                "temporal-server",
                "prometheus",
                "grafana",
            ],
        )
        self.assertEqual(len(entries), 10)
        self.assertEqual(len({entry["compose_reference"] for entry in entries}), 10)

        def verify(
            policy_candidate: Path, compose_candidate: Path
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
                    str(ROOT),
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )

        self.assertEqual(verify(policy_path, compose_path).returncode, 0)
        with tempfile.TemporaryDirectory(prefix="engram-image-inventory-") as temporary:
            fixture_root = Path(temporary)
            fixture_policy = fixture_root / "policy.json"
            fixture_compose = fixture_root / "compose.yml"

            missing = compose_path.read_text() + (
                "\nx-unreviewed:\n  image: docker.io/library/alpine:3.22@sha256:" + "1" * 64 + "\n"
            )
            fixture_policy.write_text(policy_path.read_text())
            fixture_compose.write_text(missing)
            completed = verify(fixture_policy, fixture_compose)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("missing_from_policy", completed.stderr)

            drifted = json.loads(policy_path.read_text())
            drifted["image_inventory"][3]["compose_reference"] = drifted["image_inventory"][3][
                "compose_reference"
            ].replace("f2123f", "02123f", 1)
            fixture_policy.write_text(json.dumps(drifted))
            fixture_compose.write_text(compose_path.read_text())
            completed = verify(fixture_policy, fixture_compose)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("inventory drift", completed.stderr.lower())

            duplicated = json.loads(policy_path.read_text())
            duplicated["image_inventory"].append(dict(duplicated["image_inventory"][4]))
            duplicated["image_inventory"][-1]["id"] = "busybox-copy"
            fixture_policy.write_text(json.dumps(duplicated))
            completed = verify(fixture_policy, fixture_compose)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("duplicate reference", completed.stderr)

            unpinned = json.loads(policy_path.read_text())
            old_reference = unpinned["image_inventory"][3]["compose_reference"]
            new_reference = old_reference.split("@", 1)[0]
            unpinned["image_inventory"][3]["compose_reference"] = new_reference
            fixture_policy.write_text(json.dumps(unpinned))
            fixture_compose.write_text(
                compose_path.read_text().replace(old_reference, new_reference)
            )
            completed = verify(fixture_policy, fixture_compose)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("not an exact Docker Hub tag and digest", completed.stderr)

            malformed_tag = json.loads(policy_path.read_text())
            old_reference = malformed_tag["image_inventory"][3]["compose_reference"]
            new_reference = old_reference.replace(":2.14.4-alpine@", ":bad/tag@")
            malformed_tag["image_inventory"][3]["compose_reference"] = new_reference
            fixture_policy.write_text(json.dumps(malformed_tag))
            fixture_compose.write_text(
                compose_path.read_text().replace(old_reference, new_reference)
            )
            completed = verify(fixture_policy, fixture_compose)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("not an exact Docker Hub tag and digest", completed.stderr)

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
                    "--image-source",
                    "repository-build",
                    "--expected-artifact-name",
                    TEST_ARTIFACT_NAME,
                    "--expected-image-id",
                    TEST_IMAGE_ID,
                ],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
            )
        self.assertNotEqual(completed.returncode, 0)
        self.assertIn("failed closed", completed.stderr)

    def test_medium_secret_report_cannot_masquerade_as_clean(self) -> None:
        with (ROOT / "versions.lock").open("rb") as handle:
            trivy_version = tomllib.load(handle)["security"]["trivy"]["version"]
        image_id = TEST_IMAGE_ID
        base_report = {
            "SchemaVersion": 2,
            "ArtifactName": TEST_ARTIFACT_NAME,
            "ArtifactType": "container_image",
            "ArtifactID": image_id,
            "Metadata": {"ImageID": image_id},
            "Results": [],
            "ReportID": "hostile-secret-receipt",
            "CreatedAt": "2026-08-05T00:00:00Z",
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
        sbom = {
            "bomFormat": "CycloneDX",
            "metadata": {
                "component": {
                    "type": "container",
                    "purl": f"pkg:oci/test@{image_id.removeprefix('sha256:')}",
                },
                "tools": {"components": [{"name": "trivy", "version": trivy_version}]},
            },
            "components": [{"name": "fixture", "version": "1"}],
        }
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
                paths[name].write_text(json.dumps(payload), encoding="utf-8")

            completed = run_container_report_verifier(
                paths, image_source="external", include_misconfigurations=False
            )
            self.assertEqual(completed.returncode, 0, completed.stderr)
            self.assertIn("external image", completed.stdout)

            no_results = {key: value for key, value in base_report.items() if key != "Results"}
            for name in ("inventory", "actionable", "secrets"):
                paths[name].write_text(json.dumps(no_results), encoding="utf-8")
            completed = run_container_report_verifier(
                paths, image_source="external", include_misconfigurations=False
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("neither results nor complete image metadata", completed.stderr)

            zero_package_report = {
                **no_results,
                "Metadata": {
                    "ImageID": image_id,
                    "Size": 1024,
                    "ImageConfig": {"architecture": "arm64", "os": "linux"},
                    "Layers": [{"Digest": "sha256:" + "b" * 64}],
                },
            }
            for name in ("inventory", "actionable", "secrets"):
                paths[name].write_text(json.dumps(zero_package_report), encoding="utf-8")
            paths["sbom"].write_text(json.dumps({**sbom, "components": []}), encoding="utf-8")
            completed = run_container_report_verifier(
                paths, image_source="external", include_misconfigurations=False
            )
            self.assertEqual(completed.returncode, 0, completed.stderr)
            self.assertIn("0 SBOM components", completed.stdout)

            for name in ("inventory", "actionable", "secrets"):
                paths[name].write_text(json.dumps(base_report), encoding="utf-8")
            paths["sbom"].write_text(json.dumps(sbom), encoding="utf-8")
            completed = run_container_report_verifier(
                paths, image_source="repository-build", include_misconfigurations=False
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("has no Dockerfile misconfiguration report", completed.stderr)
            completed = run_container_report_verifier(
                paths,
                image_source="external",
                include_misconfigurations=False,
                expected_artifact_name="attacker/stale:latest",
            )
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("expected image reference", completed.stderr)

            paths["secrets"].write_text(json.dumps(secret_report), encoding="utf-8")
            completed = run_container_report_verifier(paths)
            self.assertNotEqual(completed.returncode, 0)
            self.assertIn("All-severity secret report is not empty", completed.stderr)

            malformed_reports = {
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
                    paths["secrets"].write_text(json.dumps(malformed), encoding="utf-8")
                    completed = run_container_report_verifier(paths)
                    self.assertNotEqual(completed.returncode, 0)
                    self.assertIn("failed closed", completed.stderr)

            truncated = {
                **base_report,
                "ArtifactID": "sha256:",
                "Metadata": {"ImageID": "sha256:"},
            }
            for name in ("inventory", "actionable", "secrets"):
                paths[name].write_text(json.dumps(truncated), encoding="utf-8")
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
