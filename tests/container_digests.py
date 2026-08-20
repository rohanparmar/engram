#!/usr/bin/env python3
"""Reject mutable container references and verify locked multiarch images."""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tomllib


ROOT = Path(__file__).resolve().parents[1]
DIGEST = re.compile(r"sha256:[0-9a-f]{64}$")
DEBIAN_PACKAGE_PIN = re.compile(r"[a-z0-9][a-z0-9+.-]+=[0-9][A-Za-z0-9.+:~\-]*$")
MIGRATOR_CONTEXT_ALLOWLIST = [
    "**",
    "!db/",
    "!db/container/",
    "!db/container/gosu-wrapper.sh",
    "!deploy/",
    "!deploy/compose/",
    "!deploy/compose/migrator/",
    "!deploy/compose/migrator/Dockerfile",
    "!deploy/compose/migrator/run.sh",
]
NATS_CONTEXT_ALLOWLIST = [
    "**",
    "!Dockerfile",
    "!nats-server.conf",
]
OTEL_CONTEXT_ALLOWLIST = [
    "**",
    "!Dockerfile",
    "!collector.yaml",
]
NATS_REVIEWED_CONTAINERS = {
    "go_1_26_7_alpine_3_24": {
        "reference": "docker.io/library/golang:1.26.7-alpine3.24@sha256:28d89ee9cc0ff9fec75c82ca201e6bf7fdf9a679d4b7b24dfa04f2bb766bb468",
        "index_digest": "28d89ee9cc0ff9fec75c82ca201e6bf7fdf9a679d4b7b24dfa04f2bb766bb468",
        "platform_digests": {
            "linux_amd64": "bf9573d7c1d2b09992e4f893ea1ef30842854846bdb8ae390468f95ea6b09062",
            "linux_arm64": "c9bc58ef02c419539a6bab6f970844ece1dd9953baf409264f2fa429378e12a7",
        },
    },
    "nats_2_14_5_alpine": {
        "reference": "docker.io/library/nats:2.14.5-alpine@sha256:d4ac35882ac65aff236cd65b9d3fa4d24332c681e1a85f94eedccd3cdd65b1da",
        "index_digest": "d4ac35882ac65aff236cd65b9d3fa4d24332c681e1a85f94eedccd3cdd65b1da",
        "platform_digests": {
            "linux_amd64": "bacc5a40233588bd10201a2576903d9bfcc3bf84261ed324e522df2666e5eefd",
            "linux_arm64": "205044f329047936e25b9946d4f8af0d13eb5af83993bb66b61a857631e94408",
        },
    },
    "alpine_3_22": {
        "reference": "docker.io/library/alpine:3.22@sha256:14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce",
        "index_digest": "14358309a308569c32bdc37e2e0e9694be33a9d99e68afb0f5ff33cc1f695dce",
        "platform_digests": {
            "linux_amd64": "7c8cb692ae09657cbc4a3f3cbd0e8d5a2690ba38386aaaf252dbb060bf5eb2e6",
            "linux_arm64": "2c9d26f410d032d5b1525aa8a873e238b05b90c4ae8618743d4311f0cc827e37",
        },
    },
}
NATS_REVIEWED_LOCK = {
    "version": "2.14.5",
    "source_revision": "d3bc0453384d00d37991b084263e59af828fa90d",
    "source_tree": "2ff55e6af42bba68811f3c4e0658753a38f42b23",
    "release_tag": "v2.14.5",
    "release_tag_object": "af90f7fd5902444a057dfe439396f6b44046967b",
    "source_archive_url": "https://codeload.github.com/nats-io/nats-server/tar.gz/d3bc0453384d00d37991b084263e59af828fa90d",
    "source_archive_sha256": "f8987be0f99c560e18730651561d36600ce026b7561947670a4653f9815ed06f",
    "source_license_sha256": "c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4",
    "go_version": "1.26.7",
    "upstream_entrypoint_sha256": "d752eca87740b788ef9b49f2c8d09278779371db672634b8c17c71719aeb42bf",
    "engram_config_sha256": "5353a2d246a4380037dc83cddc549e848e5722d58aea63bfbac343ab6aa8aa32",
}
OTEL_REVIEWED_CONTAINERS = {
    "go_1_26_7_alpine_3_24": NATS_REVIEWED_CONTAINERS["go_1_26_7_alpine_3_24"],
    "otel_collector_builder_0_159_0": {
        "reference": "docker.io/otel/opentelemetry-collector-builder:0.159.0@sha256:9a6e1bab23e0e57cd29d344d01ec4ebbb7bb79d3ad34b8040265a38a291eb0ca",
        "index_digest": "9a6e1bab23e0e57cd29d344d01ec4ebbb7bb79d3ad34b8040265a38a291eb0ca",
        "platform_digests": {
            "linux_amd64": "a60dee61ea035dd769e82a710703bc425c080aa5905a22c78c5937bc7f3162cb",
            "linux_arm64": "7a1cbd88fdb22b6616cd92a07717ec5201bf0662e8bc8401c3d6ae931b1f1345",
        },
    },
    "otel_collector_contrib_0_159_0": {
        "reference": "docker.io/otel/opentelemetry-collector-contrib:0.159.0@sha256:1f2c54a30e713fac6b3ae77a1ec84010c2007e29ced8ec666214fc2f6739c1cc",
        "index_digest": "1f2c54a30e713fac6b3ae77a1ec84010c2007e29ced8ec666214fc2f6739c1cc",
        "platform_digests": {
            "linux_amd64": "4f4276c07cee9055f2ab630a86330243f85e208c388ee697bea2a44dab896c3f",
            "linux_arm64": "64c13b48dd3c4bab8b54b0acf8af0d92b5d80a3b4558b8aeb1d1f11f7fdc9970",
        },
    },
    "busybox_1_37_0_uclibc": {
        "reference": "docker.io/library/busybox:1.37.0-uclibc@sha256:8d7b1636e974e0adfd8d945955fca609304f0a56c18799dfd032d6e661382d84",
        "index_digest": "8d7b1636e974e0adfd8d945955fca609304f0a56c18799dfd032d6e661382d84",
        "platform_digests": {
            "linux_amd64": "39a19081c6dc060c4efa25ca5845dc867e3f476e86ba8e7ee9da97bc1c2752ca",
            "linux_arm64": "1ed5eefee8538fa03f8e53b8e823f79ac3375e30574abc5a48fe9dd1e93b79d1",
        },
    },
}
OTEL_REVIEWED_LOCK = {
    "version": "0.159.0",
    "release_source_revision": "f817832365a9a2b829bc7c25feffcf8834585dea",
    "release_source_tree": "4dc89b1ff09a50c4c4529444f42981d604454909",
    "release_tag": "v0.159.0",
    "release_tag_object": "27fae3a95fdb5e52f2bebb512fbf92e4964f6521",
    "release_source_archive_url": "https://codeload.github.com/open-telemetry/opentelemetry-collector-releases/tar.gz/f817832365a9a2b829bc7c25feffcf8834585dea",
    "release_source_archive_sha256": "f87a7e33ece91c80aabfffd12170ffacbb91589f679651ab884839c9f5d9e112",
    "release_source_license_sha256": "c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4",
    "official_manifest_sha256": "8fd3ab37d90fe9a55169932668f8df866219df555f4d7f86d017c348469b5eda",
    "obi_version": "0.10.0",
    "obi_source_revision": "4a4dc7ecdb2aeba6791d02fbebb5048c0f0c1261",
    "obi_source_tree": "7a882ba341bca95b7b246550ade30d887f5e538f",
    "obi_tag_object": "6a921a5d667742cd0a633353f808f2032329ba04",
    "obi_source_archive_url": "https://github.com/open-telemetry/opentelemetry-ebpf-instrumentation/releases/download/v0.10.0/obi-v0.10.0-source-generated.tar.gz",
    "obi_source_archive_sha256": "151ef5d04bff9660743148ff20d5c833222b0b45ab15245a2968a3f7f4366dec",
    "contrib_source_revision": "1120cc0714bf4d14600105e5673c3b00fe87467a",
    "contrib_source_tree": "048889fe99177f7f8aa3cce131d0a44f6cdd4352",
    "contrib_tag_object": "c47e1537b827d77dc86120010ec4226d4ce4b798",
    "builder_version": "0.159.0",
    "go_version": "1.26.7",
    "x_mod_version": "0.40.0",
    "generated_go_mod_sha256": "af647985b25f7167bfe3a0a380eba117a032267696def15a2e9a21f29bc83692",
    "generated_go_sum_sha256": "dd2152fd91626f41158ca6888cd3712b7fd27bf2359a42d31e5effb9f0f2769c",
    "engram_config_sha256": "1619f66a683091b94846ad904b5ce88fcff81dfc0f9b16133456446d5ea0cd88",
}
OTEL_ARCHIVE_PATH_SAFETY = (
    'tar -tzf "$archive" > /tmp/engram-archive-paths || return 1; '
    'awk \'{ count = split($0, part, "/"); '
    'if (substr($0, 1, 1) == "/" || count < 2 || part[1] == "" || part[1] == "." '
    '|| part[1] == "..") exit 1; for (position = 2; position <= count; position++) '
    'if (part[position] == ".." || part[position] == "." '
    '|| (part[position] == "" && position < count)) exit 1 } '
    "END { if (NR == 0) exit 1 }' /tmp/engram-archive-paths || return 1"
)
OTEL_ARCHIVE_TYPE_SAFETY = (
    'tar -tvzf "$archive" > /tmp/engram-archive-types || return 1; '
    'awk \'substr($1, 1, 1) != "-" '
    '&& substr($1, 1, 1) != "d" { exit 1 } END { if (NR == 0) exit 1 }\' '
    "/tmp/engram-archive-types || return 1"
)
OTEL_ARCHIVE_SAFETY_FUNCTION = (
    'verify_safe_archive() { archive="$1"; '
    f"{OTEL_ARCHIVE_PATH_SAFETY}; {OTEL_ARCHIVE_TYPE_SAFETY}; "
    "}"
)
DATABASE_PACKAGE_NAMES = (
    "postgresql-18-postgis-3",
    "postgresql-18-postgis-3-scripts",
    "postgresql-18-pgvector",
)
UTIL_LINUX_SECURITY_PACKAGES = (
    ("bsdutils", "bsdutils"),
    ("libblkid1", "libblkid1"),
    ("liblastlog2", "liblastlog2-2"),
    ("libmount1", "libmount1"),
    ("libsmartcols1", "libsmartcols1"),
    ("libuuid1", "libuuid1"),
    ("login", "login"),
    ("mount", "mount"),
    ("util_linux", "util-linux"),
)
M0_011_SOURCE_INPUTS = (
    "config/container-vulnerability-policy.json",
    "config/trivy-secret.yaml",
    "db/container/Dockerfile",
    "deploy/compose/migrator/Dockerfile",
    "versions.lock",
)
M0_011_NATS_SOURCE_INPUTS = (
    "config/container-vulnerability-policy.json",
    "config/trivy-secret.yaml",
    "deploy/compose/docker-compose.yml",
    "deploy/compose/nats/Dockerfile",
    "deploy/compose/nats/Dockerfile.dockerignore",
    "deploy/compose/nats/nats-server.conf",
    "scripts/security.sh",
    "scripts/verify_container_image_inventory.py",
    "scripts/verify_container_runtime.py",
    "scripts/verify_container_scan_reports.py",
    "tests/container_digests.py",
    "versions.lock",
)
M0_011_OTEL_SOURCE_INPUTS = (
    "config/container-vulnerability-policy.json",
    "config/trivy-secret.yaml",
    "deploy/compose/docker-compose.yml",
    "deploy/compose/otel/Dockerfile",
    "deploy/compose/otel/Dockerfile.dockerignore",
    "deploy/compose/otel/collector.yaml",
    "scripts/security.sh",
    "scripts/verify_container_image_inventory.py",
    "scripts/verify_container_runtime.py",
    "scripts/verify_container_scan_reports.py",
    "tests/container_digests.py",
    "versions.lock",
)


def util_linux_security_packages(versions: dict[str, object]) -> list[str]:
    packages = versions["database"]["security_packages"]
    return [str(packages[key]) for key, _ in UTIL_LINUX_SECURITY_PACKAGES]


def validate_debian_package_pins(packages: list[str], context: str, failures: list[str]) -> None:
    for package in packages:
        if not DEBIAN_PACKAGE_PIN.fullmatch(package):
            failures.append(f"{context} has invalid Debian package pin {package!r}")


def validate_package_identities(
    packages: list[str], expected_names: tuple[str, ...], context: str, failures: list[str]
) -> None:
    names = [package.partition("=")[0] for package in packages]
    if names != list(expected_names) or len(names) != len(set(names)):
        failures.append(f"{context} package identity mapping differs from the required set")


def verify_receipt_scan_references(receipt: object, policy: object) -> list[str]:
    if not isinstance(receipt, dict) or not isinstance(receipt.get("images"), dict):
        return ["container receipt manifest has no image mapping"]
    if not isinstance(policy, dict) or not isinstance(policy.get("image_inventory"), list):
        return ["container receipt policy has no canonical image inventory"]
    failures: list[str] = []
    expected_images: dict[str, tuple[str, str]] = {}
    for entry in policy["image_inventory"]:
        if not isinstance(entry, dict):
            failures.append("container receipt policy has a malformed image entry")
            continue
        slug = entry.get("id")
        image_source = entry.get("source")
        compose_reference = entry.get("compose_reference")
        if (
            not isinstance(slug, str)
            or not slug
            or slug in expected_images
            or image_source not in {"repository-build", "external"}
            or not isinstance(compose_reference, str)
            or not compose_reference
        ):
            failures.append("container receipt policy has a malformed image identity")
            continue
        expected_images[slug] = (image_source, compose_reference)
    images = receipt["images"]
    if set(images) != set(expected_images):
        failures.append("container receipt image set differs from the canonical inventory")
    for slug, (image_source, compose_reference) in expected_images.items():
        image = images.get(slug)
        if not isinstance(image, dict):
            continue
        if image.get("image_source") != image_source:
            failures.append(f"container receipt {slug} image source differs from policy")
        if image.get("compose_reference") != compose_reference:
            failures.append(f"container receipt {slug} Compose reference differs from policy")
        scan_reference = image.get("scan_reference")
        if image_source == "repository-build":
            expected_scan_reference = f"engram-security-{slug}:local"
        else:
            expected_scan_reference = compose_reference
        if scan_reference != expected_scan_reference:
            failures.append(f"container receipt {slug} scan reference differs from the runner")
    return failures


def verify_receipt_source_inputs(
    source_inputs: object,
    source_files: object,
    required_inputs: tuple[str, ...] = M0_011_SOURCE_INPUTS,
) -> list[str]:
    failures: list[str] = []
    if not isinstance(source_inputs, dict) or set(source_inputs) != set(required_inputs):
        failures.append("M0-011 container receipt source input set differs from the required set")
        return failures
    if not isinstance(source_files, dict) or set(source_files) != set(required_inputs):
        failures.append("M0-011 container receipt source files differ from the required set")
        return failures
    for path in required_inputs:
        expected_hash = source_inputs[path]
        content = source_files[path]
        if (
            not isinstance(expected_hash, str)
            or re.fullmatch(r"[0-9a-f]{64}", expected_hash) is None
        ):
            failures.append(f"M0-011 container receipt source hash is malformed: {path}")
            continue
        if not isinstance(content, bytes) or hashlib.sha256(content).hexdigest() != expected_hash:
            failures.append(f"M0-011 container receipt source hash differs from its commit: {path}")
    return failures


def verify_receipt_source_commit(root: Path, source_commit: str) -> list[str]:
    try:
        object_type = subprocess.run(
            ["git", "-C", str(root), "cat-file", "-t", source_commit],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
    except (OSError, subprocess.CalledProcessError) as error:
        return [f"M0-011 container receipt source commit is unavailable: {error}"]
    if object_type != "commit":
        return [f"M0-011 container receipt source object is not a commit: {source_commit}"]
    return []


def verify_bound_receipt_manifest(
    root: Path, path: Path, required_inputs: tuple[str, ...]
) -> list[str]:
    try:
        receipt = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError) as error:
        return [f"M0-011 container receipt manifest is unreadable: {error}"]
    if not isinstance(receipt, dict):
        return ["M0-011 container receipt manifest is not an object"]
    source_commit = receipt.get("source_commit")
    source_tree = receipt.get("source_tree")
    source_inputs = receipt.get("source_inputs")
    if (
        not isinstance(source_commit, str)
        or re.fullmatch(r"[0-9a-f]{40}", source_commit) is None
        or not isinstance(source_tree, str)
        or re.fullmatch(r"[0-9a-f]{40}", source_tree) is None
        or not isinstance(source_inputs, dict)
    ):
        return ["M0-011 container receipt has malformed source bindings"]
    if failures := verify_receipt_source_commit(root, source_commit):
        return failures
    try:
        tree = subprocess.run(
            ["git", "-C", str(root), "rev-parse", f"{source_commit}^{{tree}}"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
        source_files = {
            source_path: subprocess.run(
                ["git", "-C", str(root), "show", f"{source_commit}:{source_path}"],
                check=True,
                capture_output=True,
            ).stdout
            for source_path in required_inputs
        }
    except (OSError, subprocess.CalledProcessError) as error:
        return [f"M0-011 container receipt source commit is unavailable: {error}"]
    failures: list[str] = []
    if tree != source_tree:
        failures.append("M0-011 container receipt source tree differs from its commit")
    failures.extend(verify_receipt_source_inputs(source_inputs, source_files, required_inputs))
    policy_bytes = source_files["config/container-vulnerability-policy.json"]
    try:
        policy = json.loads(policy_bytes)
    except json.JSONDecodeError as error:
        failures.append(f"M0-011 source-bound container policy is invalid JSON: {error}")
        return failures
    failures.extend(verify_receipt_scan_references(receipt, policy))
    return failures


def verify_m0_011_receipt_manifest(root: Path = ROOT) -> list[str]:
    return verify_bound_receipt_manifest(
        root,
        root / "docs/security/receipts/M0-011-util-linux-arm64.json",
        M0_011_SOURCE_INPUTS,
    )


def verify_partial_remediation_receipt_evidence(
    receipt: object,
    *,
    subject: str,
    source_commit: str,
    receipt_id: str,
    database_updated_at: str,
    database_downloaded_at: str,
    expected_failed: list[str],
    clean_slug: str,
    clean_image_id: str,
    image_evidence_sha256: str,
    scope: str,
    source_note: str,
    raw_report_location: str,
) -> list[str]:
    prefix = f"M0-011 {subject} receipt"
    if not isinstance(receipt, dict):
        return [f"{prefix} evidence is not an object"]
    failures: list[str] = []
    if set(receipt) != {
        "schema_version",
        "task_id",
        "scope",
        "command",
        "platform",
        "source_commit",
        "source_tree",
        "source_inputs",
        "source_note",
        "receipt_id",
        "result",
        "scanner",
        "raw_report_retention",
        "verification_boundary",
        "images",
    }:
        failures.append(f"{prefix} top-level field set differs")
    if receipt.get("schema_version") != 1 or receipt.get("task_id") != "M0-011":
        failures.append(f"{prefix} schema or task identity differs")
    if receipt.get("scope") != scope:
        failures.append(f"{prefix} scope differs")
    if receipt.get("command") != "./scripts/mise.sh exec -- ./scripts/security.sh container":
        failures.append(f"{prefix} command differs")
    if receipt.get("source_note") != source_note:
        failures.append(f"{prefix} source note differs")
    if receipt.get("raw_report_retention") != {
        "committed": False,
        "location": raw_report_location,
        "note": (
            "The ignored raw reports remain local. This manifest records their hashes and "
            "identifiers, but the committed verifier cannot recompute those values without "
            "the raw artifacts."
        ),
    }:
        failures.append(f"{prefix} raw report retention differs")
    if receipt.get("verification_boundary") != {
        "source_inputs_recomputed_from_git": True,
        "raw_artifacts_committed": False,
        "recorded_artifact_identities_recomputed_by_this_gate": False,
        "note": (
            "Git source bindings and receipt structure are independently checked. "
            "Image, inspect, report, and SBOM values are frozen observations whose content "
            "verification requires the retained local raw artifacts."
        ),
    }:
        failures.append(f"{prefix} verification boundary differs")
    if receipt.get("source_commit") != source_commit:
        failures.append(f"{prefix} differs from the frozen source commit")
    if receipt.get("receipt_id") != receipt_id:
        failures.append(f"{prefix} ID differs from the observed run")
    if receipt.get("platform") != "linux/arm64":
        failures.append(f"{prefix} platform differs from the observed runner")
    if receipt.get("result") != {
        "exit_code": 1,
        "expected_for_partial_remediation": True,
        "failed_slugs": expected_failed,
    }:
        failures.append(f"{prefix} result differs from the observed partial gate")
    if receipt.get("scanner") != {
        "name": "Trivy",
        "version": "0.70.0",
        "database_updated_at": database_updated_at,
        "database_downloaded_at": database_downloaded_at,
    }:
        failures.append(f"{prefix} scanner database identity differs")

    images = receipt.get("images")
    if not isinstance(images, dict):
        failures.append(f"{prefix} image evidence is malformed")
        return failures
    observed_image_evidence_sha256 = hashlib.sha256(
        json.dumps(images, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode()
    ).hexdigest()
    if observed_image_evidence_sha256 != image_evidence_sha256:
        failures.append(f"{prefix} image evidence digest differs")
    observed_failed: list[str] = []
    seen_report_ids: set[str] = set()
    for slug, image in images.items():
        if not isinstance(image, dict):
            failures.append(f"{prefix} {slug} evidence is malformed")
            continue
        image_source = image.get("image_source")
        expected_image_fields = {
            "compose_reference",
            "image_id",
            "image_inspect_sha256",
            "image_source",
            "scan_reference",
            "reports",
            "sbom",
        }
        if image_source not in {"repository-build", "external"}:
            failures.append(f"{prefix} {slug} image source is malformed")
        if set(image) != expected_image_fields:
            failures.append(f"{prefix} {slug} field set differs")
        for text_field in ("compose_reference", "scan_reference"):
            if not isinstance(image.get(text_field), str) or not image[text_field]:
                failures.append(f"{prefix} {slug} {text_field} is malformed")
        if re.fullmatch(r"sha256:[0-9a-f]{64}", str(image.get("image_id"))) is None:
            failures.append(f"{prefix} {slug} image ID is malformed")
        for hash_field in ("image_inspect_sha256",):
            if re.fullmatch(r"[0-9a-f]{64}", str(image.get(hash_field))) is None:
                failures.append(f"{prefix} {slug} {hash_field} is malformed")
        reports = image.get("reports")
        expected_reports = {
            "vulnerability_inventory",
            "actionable_vulnerabilities",
            "secret_findings",
        }
        if image_source == "repository-build":
            expected_reports.add("misconfigurations")
        if not isinstance(reports, dict) or set(reports) != expected_reports:
            failures.append(f"{prefix} {slug} report set is incomplete")
            continue
        malformed_reports = [
            name for name, report in reports.items() if not isinstance(report, dict)
        ]
        if malformed_reports:
            failures.extend(f"{prefix} {slug} {name} is malformed" for name in malformed_reports)
            continue
        for report_name, report in reports.items():
            vulnerability_report = report_name in {
                "vulnerability_inventory",
                "actionable_vulnerabilities",
            }
            expected_report_fields = {"occurrences", "report_id", "sha256"}
            if vulnerability_report:
                expected_report_fields.add("unique_ids")
            if set(report) != expected_report_fields:
                failures.append(f"{prefix} {slug} {report_name} field set differs")
            if (
                re.fullmatch(
                    r"[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}",
                    str(report.get("report_id")),
                )
                is None
                or re.fullmatch(r"[0-9a-f]{64}", str(report.get("sha256"))) is None
            ):
                failures.append(f"{prefix} {slug} {report_name} identity is malformed")
            else:
                report_id = report["report_id"]
                if report_id in seen_report_ids:
                    failures.append(f"{prefix} {slug} {report_name} report ID is reused")
                seen_report_ids.add(report_id)
            occurrences = report.get("occurrences")
            if isinstance(occurrences, bool) or not isinstance(occurrences, int) or occurrences < 0:
                failures.append(f"{prefix} {slug} {report_name} count is malformed")
            if vulnerability_report:
                unique_ids = report.get("unique_ids")
                if (
                    isinstance(unique_ids, bool)
                    or not isinstance(unique_ids, int)
                    or unique_ids < 0
                ):
                    failures.append(f"{prefix} {slug} {report_name} unique ID count is malformed")
                elif isinstance(occurrences, int) and not isinstance(occurrences, bool):
                    if unique_ids > occurrences:
                        failures.append(
                            f"{prefix} {slug} {report_name} unique ID count exceeds occurrences"
                        )
        actionable = reports["actionable_vulnerabilities"].get("occurrences")
        if isinstance(actionable, int) and actionable > 0:
            observed_failed.append(slug)
        if reports["secret_findings"].get("occurrences") != 0:
            failures.append(f"{prefix} {slug} did not pass the secret gate")
        sbom = image.get("sbom")
        if (
            not isinstance(sbom, dict)
            or set(sbom) != {"components", "serial_number", "sha256"}
            or isinstance(sbom.get("components"), bool)
            or not isinstance(sbom.get("components"), int)
            or sbom["components"] < 0
            or re.fullmatch(
                r"urn:uuid:[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}",
                str(sbom.get("serial_number")),
            )
            is None
            or re.fullmatch(r"[0-9a-f]{64}", str(sbom.get("sha256"))) is None
        ):
            failures.append(f"{prefix} {slug} SBOM identity is malformed")
    if observed_failed != expected_failed:
        failures.append(f"{prefix} actionable counts differ from the aggregate result")
    clean_image = images.get(clean_slug, {})
    clean_reports = clean_image.get("reports", {}) if isinstance(clean_image, dict) else {}
    if (
        not isinstance(clean_image, dict)
        or clean_image.get("image_id") != clean_image_id
        or any(
            not isinstance(clean_reports.get(name), dict)
            or clean_reports[name].get("occurrences") != 0
            for name in (
                "vulnerability_inventory",
                "actionable_vulnerabilities",
                "secret_findings",
                "misconfigurations",
            )
        )
    ):
        failures.append(f"{prefix} does not bind the clean rebuilt image")
    return failures


def verify_nats_receipt_evidence(receipt: object) -> list[str]:
    return verify_partial_remediation_receipt_evidence(
        receipt,
        subject="NATS",
        source_commit="0f7db102ff509a89478af6d43a5577ac8606c639",
        receipt_id="local-arm64-container-run-2026-08-20-hVlpRz",
        database_updated_at="2026-08-20T07:02:00.71353677Z",
        database_downloaded_at="2026-08-20T11:58:18.342361Z",
        expected_failed=[
            "otel",
            "minio",
            "temporal-admin-tools",
            "temporal-server",
            "grafana",
        ],
        clean_slug="nats",
        clean_image_id=("sha256:b4d32889475df7f2fa3cd899c9a94dcf0c4f429b2b144541fc8ad5f66a1ef535"),
        image_evidence_sha256="6d893c7e1b24594943aa8fa54be893ca2c6788da5659966fda6a10f752149cbe",
        scope="complete ten-image traversal; NATS Go source-rebuild remediation evidence",
        source_note=(
            "The complete local scan ran against this signed source commit; the evidence-only "
            "follow-up adds this receipt without changing the scanned inputs."
        ),
        raw_report_location=".cache/ci/security/container-run.hVlpRz",
    )


def verify_m0_011_nats_receipt_manifest(root: Path = ROOT) -> list[str]:
    path = root / "docs/security/receipts/M0-011-nats-arm64.json"
    failures = verify_bound_receipt_manifest(root, path, M0_011_NATS_SOURCE_INPUTS)
    if failures:
        return failures
    try:
        receipt = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError) as error:
        return [f"M0-011 NATS receipt manifest is unreadable: {error}"]
    failures.extend(verify_nats_receipt_evidence(receipt))
    return failures


def verify_otel_receipt_evidence(receipt: object) -> list[str]:
    return verify_partial_remediation_receipt_evidence(
        receipt,
        subject="OpenTelemetry",
        source_commit="44835b3be305664525a8da4e8380d34dd00967bf",
        receipt_id="local-arm64-container-run-2026-08-20-ZPGAd1",
        database_updated_at="2026-08-20T13:14:11.601761173Z",
        database_downloaded_at="2026-08-20T15:52:32.484042Z",
        expected_failed=["minio", "temporal-admin-tools", "temporal-server", "grafana"],
        clean_slug="otel",
        clean_image_id=("sha256:bf6b08d3fa00683b3d4860f4a1b0b0d8947c01c0bdbbcf72fe55fe36ea835788"),
        image_evidence_sha256="1fee5008c3eb007a0bb8e2358a997d56045cee06c4ce27c03b7edd03504b39fa",
        scope=(
            "complete ten-image traversal; OpenTelemetry Collector full-manifest Go "
            "source-rebuild remediation evidence"
        ),
        source_note=(
            "The complete local scan ran against this DCO-signed-off source commit; the "
            "evidence-only follow-up adds this receipt without changing the scanned inputs."
        ),
        raw_report_location=".cache/ci/security/container-run.ZPGAd1",
    )


def verify_m0_011_otel_receipt_manifest(root: Path = ROOT) -> list[str]:
    path = root / "docs/security/receipts/M0-011-otel-arm64.json"
    failures = verify_bound_receipt_manifest(root, path, M0_011_OTEL_SOURCE_INPUTS)
    if failures:
        return failures
    try:
        receipt = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError) as error:
        return [f"M0-011 OpenTelemetry receipt manifest is unreadable: {error}"]
    failures.extend(verify_otel_receipt_evidence(receipt))
    return failures


def expected_database_run(packages: list[str]) -> str:
    package_list = " ".join(f'"{package}"' for package in packages)
    return (
        "set -eux; apt-get update; mkdir -p /usr/share/doc/engram; "
        f"for package in {package_list}; do "
        'apt-cache show "$package" '
        "| awk '/^(Package|Version|Architecture|Filename|Size|SHA256):/'; "
        "printf '\\n'; done > /usr/share/doc/engram/database-direct-packages.manifest; "
        "DEBIAN_FRONTEND=noninteractive apt-get install --yes --no-install-recommends "
        f"{package_list}; "
        "dpkg-query --show --showformat='${binary:Package}\\t${Version}\\n' "
        "| sort > /usr/share/doc/engram/database-installed-packages.manifest; "
        "find /var/lib/apt/lists -mindepth 1 -delete"
    )


def expected_migrator_run(packages: list[str]) -> str:
    package_list = " ".join(f'"{package}"' for package in packages)
    return (
        "set -eux; apt-get update; "
        "DEBIAN_FRONTEND=noninteractive apt-get install --yes --no-install-recommends "
        f"{package_list}; git --version; python3 --version; "
        "find /var/lib/apt/lists -mindepth 1 -delete"
    )


def dockerfile_instructions(source: str) -> list[tuple[str, str]]:
    """Return logical Dockerfile instructions, excluding comment-only lines."""
    instructions: list[tuple[str, str]] = []
    pending = ""
    for raw in source.splitlines():
        stripped = raw.lstrip()
        if not pending and (not stripped or stripped.startswith("#")):
            continue
        continued = raw.rstrip().endswith("\\")
        piece = raw.rstrip()
        if continued:
            piece = piece[:-1]
        pending = f"{pending} {piece.strip()}".strip()
        if continued:
            continue
        keyword, separator, value = pending.partition(" ")
        if not separator:
            instructions.append((keyword.upper(), ""))
        else:
            instructions.append((keyword.upper(), value.strip()))
        pending = ""
    if pending:
        keyword, separator, value = pending.partition(" ")
        instructions.append((keyword.upper(), value.strip() if separator else ""))
    return instructions


def expected_nats_build_run(nats: dict[str, object]) -> str:
    version = str(nats["version"])
    revision = str(nats["source_revision"])
    archive_url = str(nats["source_archive_url"])
    archive_sha = str(nats["source_archive_sha256"])
    go_version = str(nats["go_version"])
    return (
        "set -eux; "
        f"wget -O /tmp/nats-server.tar.gz '{archive_url}'; "
        f"echo '{archive_sha}  /tmp/nats-server.tar.gz' | sha256sum -c -; "
        "tar -xzf /tmp/nats-server.tar.gz --strip-components=1; "
        "GOTOOLCHAIN=local go mod download; GOTOOLCHAIN=local go mod verify; "
        "CGO_ENABLED=0 GOTOOLCHAIN=local go build -buildvcs=false -trimpath "
        f"-ldflags '-s -w -X github.com/nats-io/nats-server/v2/server.gitCommit={revision} "
        f"-X github.com/nats-io/nats-server/v2/server.serverVersion=v{version}' "
        "-o /out/nats-server .; "
        f"test \"$(/out/nats-server --version)\" = 'nats-server: v{version}'; "
        f"go version -m /out/nats-server | grep -F 'go{go_version}'; "
        "install -D -m 0444 LICENSE /out/LICENSE"
    )


def expected_nats_instructions(versions: dict[str, object]) -> list[tuple[str, str]]:
    containers = versions["containers"]
    nats = versions["nats"]
    version = str(nats["version"])
    return [
        ("FROM", f"{containers['go_1_26_7_alpine_3_24']['reference']} AS build"),
        ("WORKDIR", "/src"),
        ("RUN", expected_nats_build_run(nats)),
        ("FROM", f"{containers['nats_2_14_5_alpine']['reference']} AS upstream"),
        ("FROM", str(containers["alpine_3_22"]["reference"])),
        ("ENV", f"NATS_SERVER={version}"),
        (
            "LABEL",
            'org.opencontainers.image.title="Engram NATS Server" '
            'org.opencontainers.image.description="Source-rebuilt NATS for Engram local Compose" '
            'org.opencontainers.image.url="https://nats.io" '
            'org.opencontainers.image.documentation="https://docs.nats.io" '
            'org.opencontainers.image.source="https://github.com/nats-io/nats-server" '
            'org.opencontainers.image.vendor="NATS.io" '
            'org.opencontainers.image.licenses="NOASSERTION" '
            f'org.opencontainers.image.version="{version}"',
        ),
        (
            "RUN",
            "addgroup -S -g 1000 nats && "
            "adduser -S -D -H -h /nonexistent -u 1000 -G nats nats && "
            "install -d -o root -g root -m 0555 /etc/nats && "
            "install -d -o nats -g nats -m 0750 /data",
        ),
        (
            "COPY",
            "--from=upstream /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt",
        ),
        ("COPY", "--from=upstream /usr/share/zoneinfo /usr/share/zoneinfo"),
        (
            "COPY",
            "--from=upstream /usr/local/bin/docker-entrypoint.sh "
            "/usr/local/bin/docker-entrypoint.sh",
        ),
        (
            "COPY",
            "--chmod=0444 nats-server.conf /etc/nats/nats-server.conf",
        ),
        ("COPY", "--from=build /out/nats-server /usr/local/bin/nats-server"),
        ("COPY", "--from=build /out/LICENSE /usr/share/licenses/nats/LICENSE"),
        ("EXPOSE", "4222 8222 6222"),
        ("USER", "1000:1000"),
        ("ENTRYPOINT", '["docker-entrypoint.sh"]'),
        ("CMD", '["nats-server", "--config", "/etc/nats/nats-server.conf"]'),
    ]


def verify_nats_dockerfile(versions: dict[str, object], root: Path = ROOT) -> list[str]:
    failures: list[str] = []
    try:
        containers = versions["containers"]
        nats = versions["nats"]
        version = nats["version"]
        revision = nats["source_revision"]
        archive_url = nats["source_archive_url"]
        archive_sha = nats["source_archive_sha256"]
        go_version = nats["go_version"]
        entrypoint_sha = nats["upstream_entrypoint_sha256"]
        config_sha = nats["engram_config_sha256"]
    except (KeyError, TypeError):
        return ["NATS source rebuild lock is incomplete"]
    if nats != NATS_REVIEWED_LOCK:
        failures.append("NATS source provenance differs from the reviewed lock")
    for name, expected_container in NATS_REVIEWED_CONTAINERS.items():
        if containers.get(name) != expected_container:
            failures.append(f"NATS {name} image identity differs from the reviewed lock")
    if not isinstance(revision, str) or re.fullmatch(r"[0-9a-f]{40}", revision) is None:
        failures.append("NATS source revision is not an immutable Git commit")
    expected_url = f"https://codeload.github.com/nats-io/nats-server/tar.gz/{revision}"
    if archive_url != expected_url:
        failures.append("NATS source archive URL differs from its immutable revision")
    for label, digest in (
        ("source archive", archive_sha),
        ("upstream entrypoint", entrypoint_sha),
        ("Engram config", config_sha),
    ):
        if not isinstance(digest, str) or re.fullmatch(r"[0-9a-f]{64}", digest) is None:
            failures.append(f"NATS {label} hash is malformed")
    dockerfile = root / "deploy/compose/nats/Dockerfile"
    try:
        source = dockerfile.read_text()
        actual = dockerfile_instructions(source)
        expected = expected_nats_instructions(versions)
    except (OSError, KeyError, TypeError) as error:
        failures.append(f"NATS Dockerfile contract is unreadable: {error}")
        return failures
    if actual != expected:
        failures.append("NATS Dockerfile instruction sequence differs from the audited program")
    if any(line.lstrip().lower().startswith("# syntax=") for line in source.splitlines()):
        failures.append("NATS Dockerfile must not select a caller-controlled syntax frontend")
    config_path = root / "deploy/compose/nats/nats-server.conf"
    try:
        actual_config_sha = hashlib.sha256(config_path.read_bytes()).hexdigest()
    except OSError as error:
        failures.append(f"NATS tracked config is unreadable: {error}")
    else:
        if actual_config_sha != config_sha:
            failures.append("NATS tracked config differs from the reviewed lock")
    ignore_file = root / "deploy/compose/nats/Dockerfile.dockerignore"
    if not ignore_file.is_file():
        failures.append("NATS build context has no Dockerfile-specific allowlist")
    else:
        active_patterns = [
            line.strip()
            for line in ignore_file.read_text().splitlines()
            if line.strip() and not line.lstrip().startswith("#")
        ]
        if active_patterns != NATS_CONTEXT_ALLOWLIST:
            failures.append("NATS Dockerfile context allowlist differs from the exact policy")
    return failures


def expected_otel_build_run(otel: dict[str, object]) -> str:
    archive_url = str(otel["release_source_archive_url"])
    archive_sha = str(otel["release_source_archive_sha256"])
    license_sha = str(otel["release_source_license_sha256"])
    manifest_sha = str(otel["official_manifest_sha256"])
    obi_archive_url = str(otel["obi_source_archive_url"])
    obi_archive_sha = str(otel["obi_source_archive_sha256"])
    config_sha = str(otel["engram_config_sha256"])
    x_mod_version = str(otel["x_mod_version"])
    go_mod_sha = str(otel["generated_go_mod_sha256"])
    go_sum_sha = str(otel["generated_go_sum_sha256"])
    return (
        f"set -eux; {OTEL_ARCHIVE_SAFETY_FUNCTION}; "
        f"wget -O /tmp/collector-release.tar.gz '{archive_url}'; "
        f"echo '{archive_sha}  /tmp/collector-release.tar.gz' | sha256sum -c -; "
        "verify_safe_archive /tmp/collector-release.tar.gz; "
        "mkdir -p /tmp/collector-release /out; "
        "tar -xzf /tmp/collector-release.tar.gz -C /tmp/collector-release "
        "--strip-components=1; "
        f"echo '{license_sha}  /tmp/collector-release/LICENSE' | sha256sum -c -; "
        f"echo '{manifest_sha}  /tmp/collector-release/distributions/otelcol-contrib/manifest.yaml' "
        "| sha256sum -c -; "
        f"wget -O /tmp/obi-source.tar.gz '{obi_archive_url}'; "
        f"echo '{obi_archive_sha}  /tmp/obi-source.tar.gz' | sha256sum -c -; "
        "verify_safe_archive /tmp/obi-source.tar.gz; "
        "mkdir -p /tmp/collector-release/internal/obi-src; "
        "tar -xzf /tmp/obi-source.tar.gz -C "
        "/tmp/collector-release/internal/obi-src --strip-components=1; "
        "cd /tmp/collector-release/distributions/otelcol-contrib; "
        "/usr/local/bin/ocb --skip-compilation --config manifest.yaml; "
        "cd _build; "
        f"GOTOOLCHAIN=local go mod edit -require=golang.org/x/mod@v{x_mod_version}; "
        "GOTOOLCHAIN=local go mod tidy; GOTOOLCHAIN=local go mod download; "
        "GOTOOLCHAIN=local go mod verify; "
        f"echo '{go_mod_sha}  go.mod' | sha256sum -c -; "
        f"echo '{go_sum_sha}  go.sum' | sha256sum -c -; "
        f"echo '{config_sha}  /src/collector.yaml' | sha256sum -c -; "
        "install -m 0444 /tmp/collector-release/LICENSE /out/LICENSE; "
        "install -D -m 0444 /src/collector.yaml "
        "/out/etc/otelcol-contrib/engram-local.yaml"
    )


def expected_otel_compile_run(otel: dict[str, object]) -> str:
    version = str(otel["version"])
    go_version = str(otel["go_version"])
    x_mod_version = str(otel["x_mod_version"])
    return (
        "set -eux; "
        "cd /tmp/collector-release/distributions/otelcol-contrib/_build; "
        "CGO_ENABLED=0 GOMAXPROCS=1 GOTOOLCHAIN=local go build -p=1 "
        "-buildvcs=false -trimpath "
        "-tags grpcnotrace -ldflags '-s -w' -o /out/otelcol-contrib .; "
        "test \"$(GOTOOLCHAIN=local go list -m -f '{{.Version}}' golang.org/x/mod)\" "
        f"= 'v{x_mod_version}'; "
        f"go version -m /out/otelcol-contrib | grep -F 'go{go_version}'; "
        "go version -m /out/otelcol-contrib | grep -F 'golang.org/x/mod' "
        f"| grep -F 'v{x_mod_version}' "
        "| grep -F 'h1:hUv+3cXcdRHz08UmSiOob7sadHig73uo5bkXxQ/tvUs='; "
        f"test \"$(/out/otelcol-contrib --version)\" = 'otelcol-contrib version {version}'"
    )


def expected_otel_instructions(versions: dict[str, object]) -> list[tuple[str, str]]:
    containers = versions["containers"]
    otel = versions["otel"]
    version = str(otel["version"])
    return [
        (
            "FROM",
            f"{containers['otel_collector_builder_0_159_0']['reference']} AS ocb",
        ),
        (
            "FROM",
            f"{containers['go_1_26_7_alpine_3_24']['reference']} AS build",
        ),
        ("WORKDIR", "/src"),
        ("COPY", "--from=ocb /usr/local/bin/ocb /usr/local/bin/ocb"),
        ("COPY", "--chmod=0444 collector.yaml /src/collector.yaml"),
        ("RUN", expected_otel_build_run(otel)),
        ("RUN", expected_otel_compile_run(otel)),
        (
            "FROM",
            f"{containers['otel_collector_contrib_0_159_0']['reference']} AS upstream",
        ),
        (
            "FROM",
            f"{containers['busybox_1_37_0_uclibc']['reference']} AS health-probe",
        ),
        ("FROM", "scratch"),
        ("ENV", f"OTELCOL_VERSION={version}"),
        (
            "LABEL",
            'org.opencontainers.image.title="Engram local OpenTelemetry Collector" '
            'org.opencontainers.image.description="Official Contrib manifest source build for Engram local Compose" '
            'org.opencontainers.image.url="https://opentelemetry.io" '
            'org.opencontainers.image.documentation="https://opentelemetry.io/docs/collector" '
            'org.opencontainers.image.source="https://github.com/open-telemetry/opentelemetry-collector-releases" '
            'org.opencontainers.image.vendor="OpenTelemetry Authors" '
            'org.opencontainers.image.licenses="NOASSERTION" '
            f'org.opencontainers.image.version="{version}"',
        ),
        (
            "COPY",
            "--from=upstream /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt",
        ),
        ("COPY", "--from=health-probe /bin/busybox /engram/bin/busybox"),
        ("COPY", "--from=build /out/otelcol-contrib /otelcol-contrib"),
        (
            "COPY",
            "--from=build /out/LICENSE /usr/share/licenses/opentelemetry-collector/LICENSE",
        ),
        (
            "COPY",
            "--from=build /out/etc/otelcol-contrib /etc/otelcol-contrib",
        ),
        ("EXPOSE", "4317 4318 8889 13133"),
        ("USER", "10001:10001"),
        ("ENTRYPOINT", '["/otelcol-contrib"]'),
        ("CMD", '["--config", "/etc/otelcol-contrib/engram-local.yaml"]'),
    ]


def verify_otel_dockerfile(versions: dict[str, object], root: Path = ROOT) -> list[str]:
    failures: list[str] = []
    try:
        containers = versions["containers"]
        otel = versions["otel"]
    except (KeyError, TypeError):
        return ["OpenTelemetry source rebuild lock is incomplete"]
    if otel != OTEL_REVIEWED_LOCK:
        failures.append("OpenTelemetry source provenance differs from the reviewed lock")
    for name, expected_container in OTEL_REVIEWED_CONTAINERS.items():
        if containers.get(name) != expected_container:
            failures.append(f"OpenTelemetry {name} image identity differs from the reviewed lock")
    revision = otel.get("release_source_revision")
    archive_url = otel.get("release_source_archive_url")
    if not isinstance(revision, str) or re.fullmatch(r"[0-9a-f]{40}", revision) is None:
        failures.append("OpenTelemetry release source revision is not an immutable Git commit")
    if archive_url != (
        "https://codeload.github.com/open-telemetry/opentelemetry-collector-releases/"
        f"tar.gz/{revision}"
    ):
        failures.append("OpenTelemetry source archive URL differs from its immutable revision")
    for label in (
        "release_source_archive_sha256",
        "release_source_license_sha256",
        "official_manifest_sha256",
        "obi_source_archive_sha256",
        "generated_go_mod_sha256",
        "generated_go_sum_sha256",
        "engram_config_sha256",
    ):
        if re.fullmatch(r"[0-9a-f]{64}", str(otel.get(label))) is None:
            failures.append(f"OpenTelemetry {label} is malformed")
    dockerfile = root / "deploy/compose/otel/Dockerfile"
    try:
        source = dockerfile.read_text()
        actual = dockerfile_instructions(source)
        expected = expected_otel_instructions(versions)
    except (OSError, KeyError, TypeError) as error:
        return [f"OpenTelemetry Dockerfile contract is unreadable: {error}"]
    if actual != expected:
        failures.append(
            "OpenTelemetry Dockerfile instruction sequence differs from the audited program"
        )
    if any(line.lstrip().lower().startswith("# syntax=") for line in source.splitlines()):
        failures.append(
            "OpenTelemetry Dockerfile must not select a caller-controlled syntax frontend"
        )
    config_path = root / "deploy/compose/otel/collector.yaml"
    try:
        actual_sha = hashlib.sha256(config_path.read_bytes()).hexdigest()
    except OSError as error:
        failures.append(f"OpenTelemetry collector config is unreadable: {error}")
    else:
        if actual_sha != otel.get("engram_config_sha256"):
            failures.append("OpenTelemetry collector config differs from the reviewed lock")
    ignore_file = root / "deploy/compose/otel/Dockerfile.dockerignore"
    if not ignore_file.is_file():
        failures.append("OpenTelemetry build context has no Dockerfile-specific allowlist")
    else:
        active_patterns = [
            line.strip()
            for line in ignore_file.read_text().splitlines()
            if line.strip() and not line.lstrip().startswith("#")
        ]
        if active_patterns != OTEL_CONTEXT_ALLOWLIST:
            failures.append(
                "OpenTelemetry Dockerfile context allowlist differs from the exact policy"
            )
    return failures


def shell_words(value: str, context: str, failures: list[str]) -> list[str]:
    try:
        return shlex.split(value, comments=False, posix=True)
    except ValueError as error:
        failures.append(f"database Dockerfile has malformed {context}: {error}")
        return []


def scan_dockerfiles(root: Path = ROOT) -> list[str]:
    failures: list[str] = []
    for dockerfile in root.rglob("Dockerfile*"):
        if any(part in {".cache", ".git"} for part in dockerfile.parts):
            continue
        aliases: set[str] = set()
        for number, raw in enumerate(dockerfile.read_text().splitlines(), start=1):
            line = raw.strip()
            if line.lower().startswith("# syntax="):
                frontend = line.split("=", 1)[1].strip()
                if "@" not in frontend or not DIGEST.fullmatch(frontend.rsplit("@", 1)[1]):
                    failures.append(
                        f"{dockerfile.relative_to(root)}:{number}: mutable syntax frontend {frontend}"
                    )
                continue
            if not line.upper().startswith("FROM "):
                continue
            parts = shlex.split(line)
            image_index = 1
            while image_index < len(parts) and parts[image_index].startswith("--"):
                image_index += 1
            if image_index >= len(parts):
                failures.append(f"{dockerfile.relative_to(root)}:{number}: malformed FROM")
                continue
            image = parts[image_index]
            if image not in aliases and image != "scratch":
                if "@" not in image or not DIGEST.fullmatch(image.rsplit("@", 1)[1]):
                    failures.append(
                        f"{dockerfile.relative_to(root)}:{number}: mutable FROM {image}"
                    )
            upper = [part.upper() for part in parts]
            if "AS" in upper:
                aliases.add(parts[upper.index("AS") + 1])
    return failures


def verify_database_dockerfile(versions: dict[str, object], root: Path = ROOT) -> list[str]:
    dockerfile = root / "db/container/Dockerfile"
    source = dockerfile.read_text()
    failures: list[str] = []
    expected_base = str(versions["containers"]["postgres_18_4"]["reference"])
    instructions = dockerfile_instructions(source)
    from_values = [value for keyword, value in instructions if keyword == "FROM"]
    if from_values != [expected_base]:
        failures.append("database Dockerfile base differs from versions.lock")

    packages = versions["database"]["packages"]
    expected_packages = [
        *(str(packages[key]) for key in ("postgis", "postgis_scripts", "pgvector")),
        *util_linux_security_packages(versions),
    ]
    validate_debian_package_pins(expected_packages, "database lock", failures)
    validate_package_identities(
        expected_packages,
        (*DATABASE_PACKAGE_NAMES, *(name for _, name in UTIL_LINUX_SECURITY_PACKAGES)),
        "database lock",
        failures,
    )
    run_values = [value for keyword, value in instructions if keyword == "RUN"]
    executable = " ; ".join(run_values)
    expected_instructions = [
        ("FROM", expected_base),
        ("RUN", expected_database_run(expected_packages)),
        ("COPY", "--chmod=0755 gosu-wrapper.sh /usr/local/bin/gosu"),
        ("USER", "postgres"),
        (
            "LABEL",
            'org.opencontainers.image.title="Engram PostgreSQL runtime" '
            'org.opencontainers.image.description="Minimal PostgreSQL 18 runtime with PostGIS and pgvector" '
            'org.opencontainers.image.source="https://github.com/generalrobotics/engram" '
            'org.opencontainers.image.licenses="NOASSERTION"',
        ),
    ]
    if instructions != expected_instructions:
        failures.append("database Dockerfile instruction sequence differs from the audited program")
    if run_values != [expected_database_run(expected_packages)]:
        failures.append(
            "database Dockerfile contains an unsupported package-manager command "
            "or differs from the audited RUN program"
        )
    if "#" in executable:
        failures.append("database Dockerfile RUN instructions must not contain shell comments")

    inventory_patterns = re.findall(
        r"\bfor\s+package\s+in\s+(.*?)\s*;\s*do\s+"
        r"apt-cache\s+show\s+\"\$package\"",
        executable,
        flags=re.DOTALL,
    )
    if len(inventory_patterns) != 1:
        failures.append(
            "database Dockerfile must have one executable locked-package apt-cache loop"
        )
    else:
        inventory_packages = shell_words(
            inventory_patterns[0], "apt-cache package inventory", failures
        )
        if inventory_packages != expected_packages:
            failures.append("database Dockerfile apt-cache inventory differs from locked packages")

    install_patterns = re.findall(
        r"\bapt-get\s+install\s+--yes\s+--no-install-recommends\s+"
        r"(.*?)\s*;\s*dpkg-query\b",
        executable,
        flags=re.DOTALL,
    )
    if len(re.findall(r"\bapt-get\s+install\b", executable)) != 1 or len(install_patterns) != 1:
        failures.append(
            "database Dockerfile must have one executable exact-package apt-get install"
        )
    else:
        installed_packages = shell_words(
            install_patterns[0], "apt-get install package list", failures
        )
        if installed_packages != expected_packages:
            failures.append("database Dockerfile apt-get install differs from locked packages")

    target_names = [package.partition("=")[0] for package in expected_packages]
    for package_name in target_names:
        unpinned = re.compile(
            rf"(?<![A-Za-z0-9_.+-]){re.escape(package_name)}"
            rf"(?![A-Za-z0-9_.+-]|=)"
        )
        if unpinned.search(executable):
            failures.append(f"database Dockerfile uses unpinned executable package {package_name}")
    if re.search(r"^\s*ARG\s+", source, re.MULTILINE | re.IGNORECASE):
        failures.append("database build locks must not be caller-overridable arguments")
    return failures


def verify_ros_dockerfile(versions: dict[str, object], root: Path = ROOT) -> list[str]:
    """Bind the ROS adapter Dockerfile to the separately reviewed image lock."""
    dockerfile = root / "adapters/ros2/Dockerfile"
    source = dockerfile.read_text()
    expected_base = str(versions["containers"]["ros_lyrical_base"]["reference"])
    instructions = dockerfile_instructions(source)
    from_values = [value for keyword, value in instructions if keyword == "FROM"]
    failures: list[str] = []
    if from_values != [expected_base]:
        failures.append("ROS adapter Dockerfile base differs from versions.lock")
    if re.search(r"^\s*ARG\s+", source, re.MULTILINE | re.IGNORECASE):
        failures.append("ROS adapter base lock must not be caller-overridable")
    return failures


def verify_migrator_dockerfile(versions: dict[str, object], root: Path = ROOT) -> list[str]:
    """Bind the migration runner to its base, direct packages, wrapper, and user."""
    dockerfile = root / "deploy/compose/migrator/Dockerfile"
    source = dockerfile.read_text()
    failures: list[str] = []
    expected_base = str(versions["containers"]["postgres_18_4"]["reference"])
    instructions = dockerfile_instructions(source)
    from_values = [value for keyword, value in instructions if keyword == "FROM"]
    if from_values != [expected_base]:
        failures.append("migrator Dockerfile base differs from versions.lock")

    compose = versions["compose"]
    expected_packages = [
        f"git={compose['migrator_git']}",
        f"python3-minimal={compose['migrator_python']}",
        *util_linux_security_packages(versions),
    ]
    validate_debian_package_pins(expected_packages, "migrator lock", failures)
    validate_package_identities(
        expected_packages,
        ("git", "python3-minimal", *(name for _, name in UTIL_LINUX_SECURITY_PACKAGES)),
        "migrator lock",
        failures,
    )
    run_values = [value for keyword, value in instructions if keyword == "RUN"]
    executable = " ; ".join(run_values)
    expected_instructions = [
        ("FROM", expected_base),
        ("USER", "0:0"),
        ("RUN", expected_migrator_run(expected_packages)),
        ("COPY", "--chmod=0755 db/container/gosu-wrapper.sh /usr/local/bin/gosu"),
        (
            "COPY",
            "--chmod=0555 deploy/compose/migrator/run.sh /engram/bin/run-migration",
        ),
        ("ENV", "ENGRAM_PSQL_BIN=/usr/bin/psql ENGRAM_PG_DUMP_BIN=/usr/bin/pg_dump"),
        ("USER", "postgres"),
        (
            "LABEL",
            'org.opencontainers.image.title="Engram local migration runner" '
            'org.opencontainers.image.description="Pinned Git, Python, and PostgreSQL client for canonical migrations" '
            'org.opencontainers.image.source="https://github.com/generalrobotics/engram" '
            'org.opencontainers.image.licenses="NOASSERTION"',
        ),
    ]
    if instructions != expected_instructions:
        failures.append("migrator Dockerfile instruction sequence differs from the audited program")
    if run_values != [expected_migrator_run(expected_packages)]:
        failures.append(
            "migrator Dockerfile contains an unsupported package-manager command "
            "or differs from the audited RUN program"
        )
    install_patterns = re.findall(
        r"\bapt-get\s+install\s+--yes\s+--no-install-recommends\s+"
        r"(.*?)\s*;\s*git\s+--version\b",
        executable,
        flags=re.DOTALL,
    )
    install_expression = install_patterns[0] if len(install_patterns) == 1 else ""
    if len(re.findall(r"\bapt-get\s+install\b", executable)) != 1 or len(install_patterns) != 1:
        failures.append("migrator Dockerfile must have one exact-package apt-get install")
    else:
        installed_packages = shell_words(
            install_expression, "migrator apt-get install package list", failures
        )
        if installed_packages != expected_packages:
            failures.append("migrator Dockerfile apt-get install differs from locked packages")

    for package in expected_packages:
        package_name = package.partition("=")[0]
        unpinned = re.compile(
            rf"(?<![A-Za-z0-9_.+-]){re.escape(package_name)}"
            rf"(?![A-Za-z0-9_.+-]|=)"
        )
        if unpinned.search(install_expression):
            failures.append(f"migrator Dockerfile uses unpinned executable package {package_name}")

    copy_values = [value for keyword, value in instructions if keyword == "COPY"]
    expected_copies = [
        "--chmod=0755 db/container/gosu-wrapper.sh /usr/local/bin/gosu",
        "--chmod=0555 deploy/compose/migrator/run.sh /engram/bin/run-migration",
    ]
    if copy_values != expected_copies:
        failures.append("migrator Dockerfile copies must use the tracked wrappers exactly once")

    ignore_file = root / "deploy/compose/migrator/Dockerfile.dockerignore"
    if not ignore_file.is_file():
        failures.append("migrator root build context has no Dockerfile-specific allowlist")
    else:
        active_patterns = [
            line.strip()
            for line in ignore_file.read_text().splitlines()
            if line.strip() and not line.lstrip().startswith("#")
        ]
        if active_patterns != MIGRATOR_CONTEXT_ALLOWLIST:
            failures.append("migrator Dockerfile context allowlist differs from the exact policy")

    user_values = [value for keyword, value in instructions if keyword == "USER"]
    if not user_values or user_values[-1] != "postgres":
        failures.append("migrator Dockerfile must finish as USER postgres")
    if re.search(r"^\s*ARG\s+", source, re.MULTILINE | re.IGNORECASE):
        failures.append("migrator build locks must not be caller-overridable arguments")
    return failures


def verify_remote(name: str, container: dict[str, object]) -> list[str]:
    reference = str(container["reference"])
    try:
        completed = subprocess.run(
            ["docker", "buildx", "imagetools", "inspect", "--raw", reference],
            check=False,
            capture_output=True,
        )
    except OSError as error:
        return [f"{name}: Docker invocation failed: {error}"]
    if completed.returncode != 0:
        stderr = completed.stderr.decode(errors="replace").strip()
        return [f"{name}: remote digest inspection failed: {stderr}"]

    failures: list[str] = []
    actual_index = hashlib.sha256(completed.stdout).hexdigest()
    if actual_index != container["index_digest"]:
        failures.append(f"{name} index: expected {container['index_digest']}, got {actual_index}")
    try:
        manifest = json.loads(completed.stdout)
    except json.JSONDecodeError as error:
        return [f"{name}: remote digest inspection returned invalid JSON: {error}"]

    discovered: dict[str, str] = {}
    for item in manifest.get("manifests", []):
        platform = item.get("platform", {})
        os_name = platform.get("os")
        architecture = platform.get("architecture")
        if os_name == "linux" and architecture in {"amd64", "arm64"}:
            discovered[f"linux_{architecture}"] = item.get("digest", "").removeprefix("sha256:")

    expected = container["platform_digests"]
    for key in ("linux_amd64", "linux_arm64"):
        if discovered.get(key) != expected[key]:
            failures.append(
                f"{name} {key}: expected {expected[key]}, got {discovered.get(key, 'missing')}"
            )
    return failures


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--remote", action="store_true")
    args = parser.parse_args()

    with (ROOT / "versions.lock").open("rb") as handle:
        versions = tomllib.load(handle)
    containers = versions["containers"]

    failures = scan_dockerfiles()
    failures.extend(verify_database_dockerfile(versions))
    failures.extend(verify_ros_dockerfile(versions))
    failures.extend(verify_migrator_dockerfile(versions))
    failures.extend(verify_nats_dockerfile(versions))
    failures.extend(verify_otel_dockerfile(versions))
    failures.extend(verify_m0_011_receipt_manifest())
    failures.extend(verify_m0_011_nats_receipt_manifest())
    failures.extend(verify_m0_011_otel_receipt_manifest())
    for name, container in containers.items():
        reference = container["reference"]
        index_digest = container["index_digest"]
        if not reference.endswith(f"@sha256:{index_digest}"):
            failures.append(f"{name}: reference and recorded index digest differ")
        if not re.fullmatch(r"[0-9a-f]{64}", index_digest):
            failures.append(f"{name}: invalid index digest")
        for platform, digest in container["platform_digests"].items():
            if not re.fullmatch(r"[0-9a-f]{64}", digest):
                failures.append(f"{name}: invalid {platform} digest")
        if args.remote:
            failures.extend(verify_remote(name, container))

    if failures:
        for failure in failures:
            print(f"FAIL: {failure}", file=sys.stderr)
        return 1

    mode = "static and remote" if args.remote else "static"
    print(f"Container digest {mode} checks passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
