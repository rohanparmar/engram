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


ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

from dockerfile_contract import (  # noqa: E402
    dockerfile_instructions,
    dockerfile_instructions_sha256,
)
from versions_lock import VersionsLockError, load_versions_lock  # noqa: E402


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
    "!builder-config.yaml",
    "!collector.yaml",
    "!collect-module-licenses.sh",
]
GRAFANA_CONTEXT_ALLOWLIST = [
    "**",
    "!Dockerfile",
]
TEMPORAL_SERVER_CONTEXT_ALLOWLIST = [
    "*",
    "!server.Dockerfile",
]
TEMPORAL_ADMIN_CONTEXT_ALLOWLIST = [
    "*",
    "!admin-tools.Dockerfile",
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
    "release_tag": "v0.159.0",
    "builder_source_revision": "f817832365a9a2b829bc7c25feffcf8834585dea",
    "builder_source_tree": "4dc89b1ff09a50c4c4529444f42981d604454909",
    "builder_tag_object": "27fae3a95fdb5e52f2bebb512fbf92e4964f6521",
    "collector_source_revision": "69c0873044e80fe1f0647a0bc5afec6244bcad76",
    "collector_source_tree": "cc4a7307e91c80494dc1efa1f787eafa8e9078c0",
    "collector_tag_object": "b3663442020694ba79ddaade3c70a50117b1903d",
    "collector_source_license_sha256": "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30",
    "contrib_source_revision": "1120cc0714bf4d14600105e5673c3b00fe87467a",
    "contrib_source_tree": "048889fe99177f7f8aa3cce131d0a44f6cdd4352",
    "contrib_tag_object": "c47e1537b827d77dc86120010ec4226d4ce4b798",
    "contrib_source_license_sha256": "c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4",
    "contrib_source_notice_sha256": "6d7a5113049e69b6068c8304f4b2b67be17ae4a4679e1534539481cdcfda3dd9",
    "builder_version": "0.159.0",
    "builder_manifest_sha256": "bb69be7dec2eadf31244368ce6e260588f7f67ceacf227100fd40665af7cd493",
    "go_version": "1.26.7",
    "x_mod_version": "0.40.0",
    "build_max_procs": 1,
    "target_os": "linux",
    "target_arches": ["amd64", "arm64"],
    "module_download_mode": "noarg-plus-grpcnotrace-closure",
    "offline_module_proxy": "file:///go/pkg/mod/cache/download",
    "resolved_module_count": 485,
    "downloaded_dependency_count": 399,
    "resolved_only_dependency_count": 85,
    "source_module_list_sha256": "1d66cc758aa65b64fc533d039d41720dfe178005f9bcfdf5a9c0387b2c7ecc7e",
    "amd64_compiled_package_count": 1256,
    "amd64_compiled_package_list_sha256": "cf315aa604c159a1714af04a036a9e7c61846e971669034e16eb2e4ceda89b24",
    "amd64_compiled_dependency_count": 240,
    "amd64_compiled_module_list_sha256": "5ac146f44e13775da263ffddff63cd2ca97c41de2f00559947b1662506bf53de",
    "arm64_compiled_package_count": 1252,
    "arm64_compiled_package_list_sha256": "ac1f864cf4619daa52622dc7eabfbe09ac40b6b118b111be0be9010ecb59ed88",
    "arm64_compiled_dependency_count": 239,
    "arm64_compiled_module_list_sha256": "637f1f34470c4c28f0a408e248f024110f0250c02fc41cb9380792522011bba7",
    "module_list_sha256": "24a068571094139a140308dc8e212963b4f6826b48e540c713998c32a8f3c649",
    "module_graph_edge_count": 5067,
    "module_graph_sha256": "311e578b7de7530e8c6477b2bf412e326c804c44081ef612ae1f0460eb7772f5",
    "generated_components_go_sha256": "b40cd0711447a68e7dce6c187dc921030d10d56cd473dd334646a6de4ad6d55f",
    "generated_main_go_sha256": "dcfbef3ceb01337b591c2eb5e557487f835fea78eb60db0f2b618a768e56aace",
    "generated_main_others_go_sha256": "0cd81e903710b93f8d16d205678aaeed914f334aaf63a2fda77eae845c7e5bd7",
    "generated_main_windows_go_sha256": "1e941b0fb681f58969660b0fc85d905f3c15a735e1212a25c76c336b604ade2c",
    "generated_go_mod_sha256": "2d0c87f62bf33853db61ecbb83b0665d6e4c00458d21bf73fb809b46682d279f",
    "generated_go_sum_sha256": "30c8da80c3723ced928d5085ece8e28ea110d83cb199767f9427852456698f2b",
    "module_license_collector_sha256": "77ddfc97b303ef6479b6f8cd00e5d09d7986a9916c1819fa0d0b5667aa897298",
    "non_legal_name_collision_count": 25,
    "non_legal_name_collision_sha256": "caa52a5947c08d62f2b5b3ca898476f5cd25fd6686fee832cc8e72226474ce13",
    "engram_config_sha256": "1619f66a683091b94846ad904b5ce88fcff81dfc0f9b16133456446d5ea0cd88",
}
TEMPORAL_REVIEWED_CONTAINERS = {
    "go_1_26_7_alpine_3_24": NATS_REVIEWED_CONTAINERS["go_1_26_7_alpine_3_24"],
    "alpine_3_23_5": {
        "reference": "docker.io/library/alpine:3.23.5@sha256:fd791d74b68913cbb027c6546007b3f0d3bc45125f797758156952bc2d6daf40",
        "index_digest": "fd791d74b68913cbb027c6546007b3f0d3bc45125f797758156952bc2d6daf40",
        "platform_digests": {
            "linux_amd64": "1beb0dc0a51de7ff38e3b5274078a2e0b81113ba5c7535e1a03d5913a5edbda3",
            "linux_arm64": "d858bb5442632a31bd4bca6c5e601dbe6b536fd7942092ea6a08a0a95805693c",
        },
    },
}
TEMPORAL_REVIEWED_LOCK = {
    "version": "1.31.2",
    "source_revision": "19a774302c613da9adc4436ab14278ccdca8e0a5",
    "source_tree": "ffd7f02fe0639e9faf2b97702eb3ea0944bd48de",
    "release_tag": "v1.31.2",
    "source_archive_url": "https://codeload.github.com/temporalio/temporal/tar.gz/19a774302c613da9adc4436ab14278ccdca8e0a5",
    "source_archive_sha256": "e034c4ff9ef8ae7d4a326bddb9f6793bee6255285cc19f9b58874d8ee21eb3e8",
    "source_archive_members": 4040,
    "source_archive_regular_bytes": 32737304,
    "source_archive_symlinks": 2,
    "source_license_sha256": "6aab9afd99ceb1dcaf6a0d91386b46baef9bce17ae4006044e0f231e31430b69",
    "source_go_mod_sha256": "5ecf425f4a0b7ac4ba5919914a669ced33f3f1c46d2fd27eaba455a2c2617864",
    "source_go_sum_sha256": "5278f88a4a32cd24a7b88f2fbe9150936c4fd6ec0a0f8f331842d7cfbc497f0a",
    "patched_go_mod_sha256": "79be90fbefac4f53f60e20defee3b9b013278b5c8204a7b440aace9d9c5dccab",
    "patched_go_sum_sha256": "bdb4071c3e5e6b3e54d33ac179d2c32056f8abe840286c9468ed4ff6736dbec8",
    "entrypoint_sha256": "88f66ffd67da3aed10bcba01ce22f604b6b378db51cbf34bbcd5eab50f71f1f1",
    "go_version": "1.26.7",
    "x_net_version": "0.56.0",
    "x_text_version": "0.39.0",
    "grpc_version": "1.82.1",
    "elasticsearch_tool_version": "0.0.1",
    "runtime_packages": {
        "ca_certificates": "20260611-r0",
        "tzdata": "2026c-r0",
        "zlib": "1.3.2-r0",
    },
}
TEMPORAL_CLI_REVIEWED_LOCK = {
    "version": "1.7.3",
    "source_revision": "1d8f321f3fccdca740d359a8ae5704b5bb35ff01",
    "source_tree": "77fdd93dd0404091788515d849830e3f1c9068d4",
    "release_tag": "v1.7.3",
    "source_archive_url": "https://codeload.github.com/temporalio/cli/tar.gz/1d8f321f3fccdca740d359a8ae5704b5bb35ff01",
    "source_archive_sha256": "ef18af8e1262e088de881a3c569173f09187f1c631042923e6c201e1f1723bdd",
    "source_archive_members": 144,
    "source_archive_regular_bytes": 1619468,
    "source_archive_symlinks": 0,
    "source_license_sha256": "692992f9a78f825b332d03f9b98aeb6cd5823ae884572af02e79f17327aa0612",
    "source_go_mod_sha256": "62fe172d5ed3a517742028b1dc08e2fd7c8891344f5d3b5db0c7d81ddd15ed11",
    "source_go_sum_sha256": "9d6f79c0701d9060360bd5d624e8e51a98eb01c394bcc7bfa93d8d88727e6d80",
    "patched_go_mod_sha256": "7798ac728503dc2a230ae373d1808560b279450746cc22ff8a1e4197fda22a11",
    "patched_go_sum_sha256": "3a732d998b4b397209eac6f2ef414b20040aebb620c6d27c83ed54e0b1361bc4",
    "go_version": "1.26.7",
    "x_net_version": "0.56.0",
    "x_text_version": "0.39.0",
    "grpc_version": "1.82.1",
}
GRAFANA_REVIEWED_CONTAINERS = {
    "go_1_26_7_alpine_3_24": NATS_REVIEWED_CONTAINERS["go_1_26_7_alpine_3_24"],
    "node_24_19_0_alpine_3_23": {
        "reference": "docker.io/library/node:24.19.0-alpine3.23@sha256:244cc2b53f46f9e876304391d17682b0ddae9ac33491f4857e25e35a36ba7995",
        "index_digest": "244cc2b53f46f9e876304391d17682b0ddae9ac33491f4857e25e35a36ba7995",
        "platform_digests": {
            "linux_amd64": "5098ee4035c58ce842bf97c2f55222ed9cb6c5b293cfaf0d4d27dbfa74d968a7",
            "linux_arm64": "0bec8ae3de29fa4871b6795ee7810f712997aa1102684791ae00bb786f64efdf",
        },
    },
    "alpine_3_23_5": TEMPORAL_REVIEWED_CONTAINERS["alpine_3_23_5"],
}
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
M0_011_OTEL_LEGACY_SOURCE_INPUTS = (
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
M0_011_OTEL_MINIMAL_BUILD_INPUTS = (
    *M0_011_OTEL_LEGACY_SOURCE_INPUTS[:5],
    "deploy/compose/otel/builder-config.yaml",
    *M0_011_OTEL_LEGACY_SOURCE_INPUTS[5:],
)
M0_011_OTEL_MINIMAL_VERIFIER_INPUTS = (
    "scripts/versions_lock.py",
    "scripts/verify_container_runtime.py",
    "tests/container_digest_selftest.py",
    "tests/container_digests.py",
    "tests/security_baseline_selftest.py",
    "tests/telemetry_contracts.py",
)
M0_011_TEMPORAL_SOURCE_INPUTS = (
    "config/container-vulnerability-policy.json",
    "config/trivy-secret.yaml",
    "deploy/compose/docker-compose.yml",
    "deploy/compose/temporal/admin-tools.Dockerfile",
    "deploy/compose/temporal/admin-tools.Dockerfile.dockerignore",
    "deploy/compose/temporal/server.Dockerfile",
    "deploy/compose/temporal/server.Dockerfile.dockerignore",
    "scripts/security.sh",
    "scripts/verify_container_image_inventory.py",
    "scripts/verify_container_runtime.py",
    "scripts/verify_container_scan_reports.py",
    "tests/container_digests.py",
    "versions.lock",
)
M0_011_GRAFANA_VEX_SOURCE_INPUTS = (
    "config/container-vulnerability-policy.json",
    "config/grafana-tempo.openvex.json",
    "config/trivy-secret.yaml",
    "deploy/compose/docker-compose.yml",
    "deploy/compose/grafana/Dockerfile",
    "deploy/compose/grafana/Dockerfile.dockerignore",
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


def verify_receipt_source_bindings(
    root: Path, receipt: object, required_inputs: tuple[str, ...]
) -> tuple[list[str], dict[str, bytes] | None]:
    if not isinstance(receipt, dict):
        return ["M0-011 container receipt manifest is not an object"], None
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
        return ["M0-011 container receipt has malformed source bindings"], None
    if failures := verify_receipt_source_commit(root, source_commit):
        return failures, None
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
        return [f"M0-011 container receipt source commit is unavailable: {error}"], None
    failures: list[str] = []
    if tree != source_tree:
        failures.append("M0-011 container receipt source tree differs from its commit")
    failures.extend(verify_receipt_source_inputs(source_inputs, source_files, required_inputs))
    return failures, source_files


def verify_receipt_verifier_bindings(
    root: Path, receipt: object, required_inputs: tuple[str, ...]
) -> list[str]:
    if not isinstance(receipt, dict):
        return ["M0-011 container receipt manifest is not an object"]
    binding_fields = ("verifier_commit", "verifier_tree", "verifier_inputs")
    present_fields = [field for field in binding_fields if field in receipt]
    if not present_fields:
        return []
    if len(present_fields) != len(binding_fields):
        return ["M0-011 container receipt has incomplete verifier bindings"]
    verifier_receipt = {
        "source_commit": receipt["verifier_commit"],
        "source_tree": receipt["verifier_tree"],
        "source_inputs": receipt["verifier_inputs"],
    }
    failures, _ = verify_receipt_source_bindings(root, verifier_receipt, required_inputs)
    return [failure.replace("source", "verifier", 1) for failure in failures]


def verify_bound_receipt_manifest(
    root: Path, path: Path, required_inputs: tuple[str, ...]
) -> list[str]:
    try:
        receipt = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError) as error:
        return [f"M0-011 container receipt manifest is unreadable: {error}"]
    failures, source_files = verify_receipt_source_bindings(root, receipt, required_inputs)
    if source_files is None:
        return failures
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
    clean_images: dict[str, str],
    image_evidence_sha256: str,
    scope: str,
    source_note: str,
    raw_report_location: str,
    vex_fixed_images: dict[str, tuple[str, int]] | None = None,
) -> list[str]:
    prefix = f"M0-011 {subject} receipt"
    vex_fixed_images = vex_fixed_images or {}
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
        if slug in vex_fixed_images:
            expected_reports.add("vex_adjudicated_vulnerabilities")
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
                "vex_adjudicated_vulnerabilities",
            }
            expected_report_fields = {"occurrences", "report_id", "sha256"}
            if vulnerability_report:
                expected_report_fields.add("unique_ids")
            if report_name == "vex_adjudicated_vulnerabilities":
                expected_report_fields.update({"modified_occurrences", "modified_unique_ids"})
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
            if report_name == "vex_adjudicated_vulnerabilities":
                modified_occurrences = report.get("modified_occurrences")
                modified_unique_ids = report.get("modified_unique_ids")
                if (
                    isinstance(modified_occurrences, bool)
                    or not isinstance(modified_occurrences, int)
                    or modified_occurrences < 0
                    or isinstance(modified_unique_ids, bool)
                    or not isinstance(modified_unique_ids, int)
                    or modified_unique_ids < 0
                ):
                    failures.append(f"{prefix} {slug} {report_name} modified count is malformed")
                elif modified_unique_ids > modified_occurrences:
                    failures.append(
                        f"{prefix} {slug} {report_name} modified unique ID count exceeds occurrences"
                    )
        actionable_report_name = (
            "vex_adjudicated_vulnerabilities"
            if slug in vex_fixed_images
            else "actionable_vulnerabilities"
        )
        actionable = reports[actionable_report_name].get("occurrences")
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
    for clean_slug, clean_image_id in clean_images.items():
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
            noun = "images" if len(clean_images) > 1 else "image"
            failures.append(f"{prefix} does not bind the clean rebuilt {noun}")
            break
    for vex_slug, (vex_image_id, fixed_count) in vex_fixed_images.items():
        vex_image = images.get(vex_slug, {})
        vex_reports = vex_image.get("reports", {}) if isinstance(vex_image, dict) else {}
        raw_inventory = vex_reports.get("vulnerability_inventory", {})
        raw_actionable = vex_reports.get("actionable_vulnerabilities", {})
        adjudicated = vex_reports.get("vex_adjudicated_vulnerabilities", {})
        if (
            not isinstance(vex_image, dict)
            or vex_image.get("image_id") != vex_image_id
            or not isinstance(raw_inventory, dict)
            or raw_inventory.get("occurrences") != fixed_count
            or raw_inventory.get("unique_ids") != fixed_count
            or not isinstance(raw_actionable, dict)
            or raw_actionable.get("occurrences") != fixed_count
            or raw_actionable.get("unique_ids") != fixed_count
            or not isinstance(adjudicated, dict)
            or adjudicated.get("occurrences") != 0
            or adjudicated.get("unique_ids") != 0
            or adjudicated.get("modified_occurrences") != fixed_count
            or adjudicated.get("modified_unique_ids") != fixed_count
            or not isinstance(vex_reports.get("secret_findings"), dict)
            or vex_reports["secret_findings"].get("occurrences") != 0
            or not isinstance(vex_reports.get("misconfigurations"), dict)
            or vex_reports["misconfigurations"].get("occurrences") != 0
        ):
            failures.append(f"{prefix} does not bind the VEX-fixed Grafana image")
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
        clean_images={
            "nats": "sha256:b4d32889475df7f2fa3cd899c9a94dcf0c4f429b2b144541fc8ad5f66a1ef535"
        },
        image_evidence_sha256="6d893c7e1b24594943aa8fa54be893ca2c6788da5659966fda6a10f752149cbe",
        scope=(
            "complete ten-image traversal; NATS rebuilt-image scan evidence only; "
            "excludes the later Go provenance manifest and verifier authority"
        ),
        source_note=(
            "The complete local scan ran against this signed source commit; the evidence-only "
            "follow-up adds this receipt without changing the scanned inputs. The receipt "
            "does not bind the later Go provenance manifest or verifier."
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
        clean_images={
            "otel": "sha256:bf6b08d3fa00683b3d4860f4a1b0b0d8947c01c0bdbbcf72fe55fe36ea835788"
        },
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
    failures = verify_bound_receipt_manifest(root, path, M0_011_OTEL_LEGACY_SOURCE_INPUTS)
    if failures:
        return failures
    try:
        receipt = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError) as error:
        return [f"M0-011 OpenTelemetry receipt manifest is unreadable: {error}"]
    failures.extend(verify_otel_receipt_evidence(receipt))
    return failures


def verify_otel_minimal_receipt_evidence(receipt: object) -> list[str]:
    prefix = "M0-011 minimal OpenTelemetry receipt"
    if not isinstance(receipt, dict):
        return [f"{prefix} evidence is not an object"]
    failures: list[str] = []
    if set(receipt) != {
        "schema_version",
        "task_id",
        "scope",
        "platform",
        "source_commit",
        "source_tree",
        "source_inputs",
        "source_note",
        "verifier_commit",
        "verifier_tree",
        "verifier_inputs",
        "verifier_note",
        "image_id",
        "scanner",
        "reports",
        "sbom",
        "raw_report_retention",
        "verification_boundary",
    }:
        failures.append(f"{prefix} top-level field set differs")
    if receipt.get("schema_version") != 2 or receipt.get("task_id") != "M0-011":
        failures.append(f"{prefix} schema or task identity differs")
    expected_scalars = {
        "scope": "one-image OpenTelemetry minimal OCB native arm64 candidate",
        "platform": "linux/arm64",
        "source_commit": "389424aec19a86fae2847c4a691ade7246b85015",
        "source_note": (
            "The local image build and one-image scan used the exact source bytes captured "
            "by this DCO-signed commit; the follow-up receipt adds evidence without changing "
            "those inputs."
        ),
        "verifier_note": (
            "The receipt verifier, runtime reader, static gates, hostile fixtures, and shared "
            "versions.lock loader are frozen by this separate DCO-signed verifier commit."
        ),
        "image_id": "sha256:77ec15404164923d594f68d5e29d9ac72fcdee95c9ff1316425062a74de66615",
    }
    for field, expected in expected_scalars.items():
        if receipt.get(field) != expected:
            failures.append(f"{prefix} {field} differs")
    if (
        not isinstance(receipt.get("verifier_commit"), str)
        or re.fullmatch(r"[0-9a-f]{40}", receipt["verifier_commit"]) is None
    ):
        failures.append(f"{prefix} verifier_commit is not a canonical commit")
    if receipt.get("scanner") != {
        "name": "Trivy",
        "version": "0.70.0",
        "database_updated_at": "2026-08-21T07:04:30.810065873Z",
        "database_downloaded_at": "2026-08-21T12:48:56.045246Z",
    }:
        failures.append(f"{prefix} scanner identity differs")
    expected_reports = {
        "vulnerability_inventory": {
            "occurrences": 0,
            "sha256": "d87f712abeefeca98e36a8cd4f1abd858e9291f0f9eb2f2ef4b17ecaa816b494",
        },
        "actionable_vulnerabilities": {
            "occurrences": 0,
            "sha256": "a598dbdaf98d08d2a64c4177adf39aa2d6c4fd4af8bc5d8624b85ff6588eb388",
        },
        "secret_findings": {
            "occurrences": 0,
            "sha256": "84c83b254029e745767876cde2f4c7447483e2a53c7cb36e7b1af47f6fafb5ee",
        },
        "misconfigurations": {
            "occurrences": 0,
            "sha256": "368db3272bb4d8a105268c6c6ee8121d9490fd82482bbf91597da45b12f22d37",
        },
        "image_inspect": {
            "sha256": "858babdada1b7034ed1f431aeb0745d291c5688a0a67e6591ee9c5ec9bc1fc28"
        },
    }
    if receipt.get("reports") != expected_reports:
        failures.append(f"{prefix} report evidence differs")
    if receipt.get("sbom") != {
        "components": 242,
        "dependencies": 243,
        "serial_number": "urn:uuid:6fe6ba39-b024-49b7-8ce5-16819466b202",
        "sha256": "87d80ee87489c10d4e8f473d161a87f285acffec8f766d71e443f8f9d6705fb8",
    }:
        failures.append(f"{prefix} SBOM evidence differs")
    if receipt.get("raw_report_retention") != {
        "committed": False,
        "location": ".cache/ci/security/otel-minimal-final.L7Ir2m",
    }:
        failures.append(f"{prefix} raw report retention differs")
    if receipt.get("verification_boundary") != {
        "source_inputs_recomputed_from_git": True,
        "verifier_inputs_recomputed_from_git": True,
        "raw_artifacts_committed": False,
        "recorded_artifact_identities_recomputed_by_this_gate": False,
        "complete_ten_image_receipt": False,
    }:
        failures.append(f"{prefix} verification boundary differs")
    return failures


def verify_m0_011_otel_minimal_receipt_manifest(root: Path = ROOT) -> list[str]:
    path = root / "docs/security/receipts/M0-011-otel-minimal-arm64.json"
    try:
        receipt = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError) as error:
        return [f"M0-011 minimal OpenTelemetry receipt is unreadable: {error}"]
    failures, _ = verify_receipt_source_bindings(root, receipt, M0_011_OTEL_MINIMAL_BUILD_INPUTS)
    failures.extend(
        verify_receipt_verifier_bindings(root, receipt, M0_011_OTEL_MINIMAL_VERIFIER_INPUTS)
    )
    failures.extend(verify_otel_minimal_receipt_evidence(receipt))
    return failures


def verify_temporal_receipt_evidence(receipt: object) -> list[str]:
    return verify_partial_remediation_receipt_evidence(
        receipt,
        subject="Temporal",
        source_commit="9855f2a3bc9bee2f2a986eb9d073a33684295496",
        receipt_id="local-arm64-container-run-2026-08-21-M2C7TO",
        database_updated_at="2026-08-20T13:14:11.601761173Z",
        database_downloaded_at="2026-08-20T18:42:42.557458Z",
        expected_failed=["minio", "grafana"],
        clean_images={
            "temporal-admin-tools": (
                "sha256:c7dd4f594e7bd30a6f79ed93afd0914fecb159109524243879f3fbb05cf408a8"
            ),
            "temporal-server": (
                "sha256:da03ecddd4f053615b87cf3453e7c3abf668aabb22d1e07e317dd917e063be47"
            ),
        },
        image_evidence_sha256="618d81d5cef87a65feedb9d9a5e41c3a0dcdf2b5d437990962907402888cb0a6",
        scope=(
            "complete ten-image traversal; Temporal server and admin-tools Go "
            "source-rebuild remediation evidence"
        ),
        source_note=(
            "The complete local scan ran against this DCO-signed-off source commit; the "
            "evidence-only follow-up adds this receipt without changing the scanned inputs."
        ),
        raw_report_location=".cache/ci/security/container-run.M2C7TO",
    )


def verify_m0_011_temporal_receipt_manifest(root: Path = ROOT) -> list[str]:
    path = root / "docs/security/receipts/M0-011-temporal-arm64.json"
    failures = verify_bound_receipt_manifest(root, path, M0_011_TEMPORAL_SOURCE_INPUTS)
    if failures:
        return failures
    try:
        receipt = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError) as error:
        return [f"M0-011 Temporal receipt manifest is unreadable: {error}"]
    failures.extend(verify_temporal_receipt_evidence(receipt))
    return failures


def verify_grafana_vex_receipt_evidence(receipt: object) -> list[str]:
    return verify_partial_remediation_receipt_evidence(
        receipt,
        subject="Grafana VEX",
        source_commit="5257b1a20bf2936cec07a28a135046fc19b44bc5",
        receipt_id="local-arm64-container-run-2026-08-21-tuQxCF",
        database_updated_at="2026-08-21T01:31:14.037676497Z",
        database_downloaded_at="2026-08-21T02:10:46.326649Z",
        expected_failed=["minio"],
        clean_images={},
        image_evidence_sha256="5a2e659800282f625ae3d29621155567d2e7d99f352376191221390db6ac977d",
        scope=(
            "complete ten-image traversal; Grafana Tempo exact-source OpenVEX fixed-status "
            "remediation evidence"
        ),
        source_note=(
            "The complete local scan ran against this DCO-signed-off source commit; the "
            "evidence-only follow-up adds this receipt without changing the scanned inputs."
        ),
        raw_report_location=".cache/ci/security/container-run.tuQxCF",
        vex_fixed_images={
            "grafana": (
                "sha256:efbf2f8f6c8eb1a733242e6b33eca619e8d4fd23ce0d1d5a7b2c9f5e0b336d88",
                2,
            )
        },
    )


def verify_m0_011_grafana_vex_receipt_manifest(root: Path = ROOT) -> list[str]:
    path = root / "docs/security/receipts/M0-011-grafana-vex-arm64.json"
    failures = verify_bound_receipt_manifest(root, path, M0_011_GRAFANA_VEX_SOURCE_INPUTS)
    if failures:
        return failures
    try:
        receipt = json.loads(path.read_text())
    except (OSError, json.JSONDecodeError) as error:
        return [f"M0-011 Grafana VEX receipt manifest is unreadable: {error}"]
    failures.extend(verify_grafana_vex_receipt_evidence(receipt))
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
        revision = nats["source_revision"]
        archive_url = nats["source_archive_url"]
        archive_sha = nats["source_archive_sha256"]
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
    builder_manifest_sha = str(otel["builder_manifest_sha256"])
    collector_revision = str(otel["collector_source_revision"])
    collector_license_sha = str(otel["collector_source_license_sha256"])
    contrib_revision = str(otel["contrib_source_revision"])
    contrib_license_sha = str(otel["contrib_source_license_sha256"])
    contrib_notice_sha = str(otel["contrib_source_notice_sha256"])
    module_license_collector_sha = str(otel["module_license_collector_sha256"])
    x_mod_version = str(otel["x_mod_version"])
    return (
        f"set -eux; echo '{builder_manifest_sha}  /src/builder-config.yaml' | sha256sum -c -; "
        f"echo '{module_license_collector_sha}  /src/collect-module-licenses.sh' | sha256sum -c -; "
        "mkdir -p /out/licenses; "
        'collector_headers="$(wget --max-redirect=0 -S -O /out/licenses/collector-LICENSE '
        f"'https://raw.githubusercontent.com/open-telemetry/opentelemetry-collector/{collector_revision}/LICENSE' 2>&1)\"; "
        "test \"$(printf '%s\\n' \"$collector_headers\" | grep -c '^  HTTP/')\" -eq 1; "
        "printf '%s\\n' \"$collector_headers\" | grep -Eq '^  HTTP/1\\.[01] 200 '; "
        f"echo '{collector_license_sha}  /out/licenses/collector-LICENSE' | sha256sum -c -; "
        'contrib_license_headers="$(wget --max-redirect=0 -S -O /out/licenses/contrib-LICENSE '
        f"'https://raw.githubusercontent.com/open-telemetry/opentelemetry-collector-contrib/{contrib_revision}/LICENSE' 2>&1)\"; "
        "test \"$(printf '%s\\n' \"$contrib_license_headers\" | grep -c '^  HTTP/')\" -eq 1; "
        "printf '%s\\n' \"$contrib_license_headers\" | grep -Eq '^  HTTP/1\\.[01] 200 '; "
        f"echo '{contrib_license_sha}  /out/licenses/contrib-LICENSE' | sha256sum -c -; "
        'contrib_notice_headers="$(wget --max-redirect=0 -S -O /out/licenses/contrib-NOTICE '
        f"'https://raw.githubusercontent.com/open-telemetry/opentelemetry-collector-contrib/{contrib_revision}/NOTICE' 2>&1)\"; "
        "test \"$(printf '%s\\n' \"$contrib_notice_headers\" | grep -c '^  HTTP/')\" -eq 1; "
        "printf '%s\\n' \"$contrib_notice_headers\" | grep -Eq '^  HTTP/1\\.[01] 200 '; "
        f"echo '{contrib_notice_sha}  /out/licenses/contrib-NOTICE' | sha256sum -c -; "
        "/usr/local/bin/ocb --skip-compilation --config /src/builder-config.yaml; "
        "cd /src/_build; "
        f"GOTOOLCHAIN=local go mod edit -require=golang.org/x/mod@v{x_mod_version}; "
        "GOTOOLCHAIN=local go mod tidy; GOTOOLCHAIN=local go mod download; "
        "GOTOOLCHAIN=local go list -deps -tags grpcnotrace . >/dev/null; "
        "GOTOOLCHAIN=local go list -m all >/dev/null; "
        "GOTOOLCHAIN=local go mod graph >/dev/null"
    )


def expected_otel_compile_run(otel: dict[str, object]) -> str:
    version = str(otel["version"])
    go_version = str(otel["go_version"])
    x_mod_version = str(otel["x_mod_version"])
    go_mod_sha = str(otel["generated_go_mod_sha256"])
    go_sum_sha = str(otel["generated_go_sum_sha256"])
    config_sha = str(otel["engram_config_sha256"])
    source_module_sha = str(otel["source_module_list_sha256"])
    module_list_sha = str(otel["module_list_sha256"])
    module_graph_sha = str(otel["module_graph_sha256"])
    collision_count = str(otel["non_legal_name_collision_count"])
    collision_sha = str(otel["non_legal_name_collision_sha256"])
    amd64_package_count = str(otel["amd64_compiled_package_count"])
    amd64_package_sha = str(otel["amd64_compiled_package_list_sha256"])
    amd64_module_count = str(otel["amd64_compiled_dependency_count"])
    amd64_module_sha = str(otel["amd64_compiled_module_list_sha256"])
    arm64_package_count = str(otel["arm64_compiled_package_count"])
    arm64_package_sha = str(otel["arm64_compiled_package_list_sha256"])
    arm64_module_count = str(otel["arm64_compiled_dependency_count"])
    arm64_module_sha = str(otel["arm64_compiled_module_list_sha256"])
    return (
        "--network=none set -eux; "
        "cd /src/_build; "
        "export CGO_ENABLED=0; "
        f"test \"$(GOTOOLCHAIN=local go env GOOS)\" = '{otel['target_os']}'; "
        'target_arch="$(GOTOOLCHAIN=local go env GOARCH)"; '
        'case "$target_arch" in '
        f"amd64) expected_package_count={amd64_package_count}; "
        f"expected_package_sha256={amd64_package_sha}; "
        f"expected_compiled_module_count={amd64_module_count}; "
        f"expected_compiled_module_sha256={amd64_module_sha} ;; "
        f"arm64) expected_package_count={arm64_package_count}; "
        f"expected_package_sha256={arm64_package_sha}; "
        f"expected_compiled_module_count={arm64_module_count}; "
        f"expected_compiled_module_sha256={arm64_module_sha} ;; "
        '*) echo "unsupported OTel target architecture: $target_arch" >&2; exit 1 ;; '
        "esac; "
        "GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly "
        "GOTOOLCHAIN=local go list -m -f "
        "'{{if and (not .Main) .Dir}}{{.Path}}@{{.Version}}{{end}}' all | "
        "sed '/^$/d' | LC_ALL=C sort > /tmp/otel-source-modules; "
        f'test "$(wc -l < /tmp/otel-source-modules)" -eq {otel["downloaded_dependency_count"]}; '
        f"echo '{source_module_sha}  /tmp/otel-source-modules' | sha256sum -c -; "
        "GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly "
        "GOTOOLCHAIN=local go list -deps -tags grpcnotrace . | "
        "LC_ALL=C sort > /tmp/otel-compiled-packages; "
        'test "$(wc -l < /tmp/otel-compiled-packages)" -eq "$expected_package_count"; '
        'echo "$expected_package_sha256  /tmp/otel-compiled-packages" | sha256sum -c -; '
        "GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly "
        "GOTOOLCHAIN=local go list -deps -tags grpcnotrace -f "
        "'{{with .Module}}{{if not .Main}}{{.Path}}@{{.Version}}{{end}}{{end}}' . | "
        "sed '/^$/d' | LC_ALL=C sort -u > /tmp/otel-compiled-modules; "
        'test "$(wc -l < /tmp/otel-compiled-modules)" -eq "$expected_compiled_module_count"; '
        'echo "$expected_compiled_module_sha256  /tmp/otel-compiled-modules" | sha256sum -c -; '
        "GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly "
        "GOTOOLCHAIN=local go list -m all > /tmp/otel-resolved-modules; "
        f'test "$(wc -l < /tmp/otel-resolved-modules)" -eq {otel["resolved_module_count"]}; '
        f"echo '{module_list_sha}  /tmp/otel-resolved-modules' | sha256sum -c -; "
        "GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off GOFLAGS=-mod=readonly "
        "GOTOOLCHAIN=local go mod graph | LC_ALL=C sort > /tmp/otel-module-graph; "
        f'test "$(wc -l < /tmp/otel-module-graph)" -eq {otel["module_graph_edge_count"]}; '
        f"echo '{module_graph_sha}  /tmp/otel-module-graph' | sha256sum -c -; "
        "GOTOOLCHAIN=local go mod verify; "
        "GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off "
        "GOFLAGS=-mod=readonly GOTOOLCHAIN=local "
        f"/src/collect-module-licenses.sh /out/licenses/go-modules {otel['downloaded_dependency_count']} "
        f"{source_module_sha} 483 35e30f23781cfd34c2ab985323dc8f3432dc84dd02fd8c30b200d308176f5198 "
        f"{collision_count} {collision_sha}; "
        f"echo '{go_mod_sha}  go.mod' | sha256sum -c -; "
        f"echo '{go_sum_sha}  go.sum' | sha256sum -c -; "
        f"echo '{otel['generated_components_go_sha256']}  components.go' | sha256sum -c -; "
        f"echo '{otel['generated_main_go_sha256']}  main.go' | sha256sum -c -; "
        f"echo '{otel['generated_main_others_go_sha256']}  main_others.go' | sha256sum -c -; "
        f"echo '{otel['generated_main_windows_go_sha256']}  main_windows.go' | sha256sum -c -; "
        f"echo '{config_sha}  /src/collector.yaml' | sha256sum -c -; "
        "install -D -m 0444 /src/collector.yaml "
        "/out/etc/otelcol-contrib/engram-local.yaml; "
        "CGO_ENABLED=0 GOMAXPROCS=1 "
        "GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off "
        "GOFLAGS=-mod=readonly GOTOOLCHAIN=local go build -p=1 "
        "-buildvcs=false -trimpath "
        "-tags grpcnotrace -ldflags '-s -w' -o /out/otelcol-contrib .; "
        'test "$(GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off '
        "GOFLAGS=-mod=readonly GOTOOLCHAIN=local go list -m -f "
        "'{{.Version}}' golang.org/x/mod)\" "
        f"= 'v{x_mod_version}'; "
        f"go version -m /out/otelcol-contrib | grep -F 'go{go_version}'; "
        'go version -m /out/otelcol-contrib | awk \'$1 == "build" && $2 == "GOOS=linux" '
        "{ found = 1 } END { exit !found }'; "
        'go version -m /out/otelcol-contrib | awk -v target_arch="$target_arch" '
        '\'$1 == "build" && $2 == "GOARCH=" target_arch { found = 1 } END { exit !found }\'; '
        "if go version -m /out/otelcol-contrib | grep -F 'golang.org/x/mod'; "
        "then exit 1; fi; "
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
        (
            "ENV",
            "GOAUTH=off GOENV=off GOINSECURE=none GONOPROXY=none GONOSUMDB=none "
            "GOPRIVATE=none GOPROXY=https://proxy.golang.org GOSUMDB=sum.golang.org "
            "GOMAXPROCS=1 GOTOOLCHAIN=local GOWORK=off HOME=/tmp",
        ),
        ("COPY", "--from=ocb /usr/local/bin/ocb /usr/local/bin/ocb"),
        ("COPY", "--chmod=0444 builder-config.yaml /src/builder-config.yaml"),
        ("COPY", "--chmod=0444 collector.yaml /src/collector.yaml"),
        ("COPY", "--chmod=0555 collect-module-licenses.sh /src/collect-module-licenses.sh"),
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
            'org.opencontainers.image.description="Minimal OCB source build for Engram local Compose" '
            'org.opencontainers.image.url="https://opentelemetry.io" '
            'org.opencontainers.image.documentation="https://opentelemetry.io/docs/collector" '
            'org.opencontainers.image.source="https://github.com/generalrobotics/engram" '
            'org.opencontainers.image.vendor="Engram Authors" '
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
            "--from=build /out/licenses /usr/share/licenses/opentelemetry-collector",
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
    if not isinstance(containers, dict) or not isinstance(otel, dict):
        return ["OpenTelemetry source rebuild lock is incomplete"]
    if otel != OTEL_REVIEWED_LOCK:
        failures.append("OpenTelemetry source provenance differs from the reviewed lock")
    for name, expected_container in OTEL_REVIEWED_CONTAINERS.items():
        if containers.get(name) != expected_container:
            failures.append(f"OpenTelemetry {name} image identity differs from the reviewed lock")
    for label in (
        "builder_source_revision",
        "builder_source_tree",
        "builder_tag_object",
        "collector_source_revision",
        "collector_source_tree",
        "collector_tag_object",
        "contrib_source_revision",
        "contrib_source_tree",
        "contrib_tag_object",
    ):
        if re.fullmatch(r"[0-9a-f]{40}", str(otel.get(label))) is None:
            failures.append(f"OpenTelemetry {label} is not an immutable Git object")
    for label in (
        "builder_manifest_sha256",
        "collector_source_license_sha256",
        "contrib_source_license_sha256",
        "contrib_source_notice_sha256",
        "generated_go_mod_sha256",
        "generated_go_sum_sha256",
        "generated_components_go_sha256",
        "generated_main_go_sha256",
        "generated_main_others_go_sha256",
        "generated_main_windows_go_sha256",
        "module_license_collector_sha256",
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
    builder_path = root / "deploy/compose/otel/builder-config.yaml"
    try:
        actual_builder_sha = hashlib.sha256(builder_path.read_bytes()).hexdigest()
    except OSError as error:
        failures.append(f"OpenTelemetry builder manifest is unreadable: {error}")
    else:
        if actual_builder_sha != otel.get("builder_manifest_sha256"):
            failures.append("OpenTelemetry builder manifest differs from the reviewed lock")
        forbidden_modules = (
            "go.opentelemetry.io/obi",
            "go.opentelemetry.io/ebpf-profiler",
            "github.com/cilium/ebpf",
        )
        try:
            builder_source = builder_path.read_text()
        except (OSError, UnicodeDecodeError) as error:
            failures.append(f"OpenTelemetry builder manifest is unreadable: {error}")
        else:
            if any(module in builder_source for module in forbidden_modules):
                failures.append(
                    "OpenTelemetry builder manifest includes an unconfigured eBPF module"
                )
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


def temporal_archive_path_admission(archive: str, paths: str, *, root: str, members: int) -> str:
    return (
        f"tar -tzf {archive} > {paths}; "
        f'awk -v root=\'{root}\' \'{{ count = split($0, part, "/"); if (substr($0, 1, 1) == "/" || count < 2 || part[1] != root || $0 ~ /[[:space:]]/ || seen[$0]++) exit 1; for (position = 2; position <= count; position++) if (part[position] == ".." || part[position] == "." || (part[position] == "" && position < count)) exit 1 }} END {{ if (NR != {members}) exit 1 }}\' {paths}'
    )


def temporal_source_type_admission(
    archive: str,
    types: str,
    *,
    members: int,
    regular_bytes: int,
    symlinks: int,
    allow_symlinks: bool,
) -> str:
    allowed = ' && type != "l"' if allow_symlinks else ""
    accounting = ' if (type == "-") regular_bytes += $3'
    if allow_symlinks:
        accounting += '; if (type == "l") symlinks++'
    symlink_check = f" || symlinks != {symlinks}" if allow_symlinks else ""
    return (
        f"tar -tvzf {archive} > {types}; "
        f'awk \'{{ type = substr($1, 1, 1); if (type != "-" && type != "d"{allowed}) exit 1;{accounting} }} END {{ if (NR != {members} || regular_bytes != {regular_bytes}{symlink_check}) exit 1 }}\' {types}'
    )


def temporal_safe_symlink_assertion(lock: dict[str, object]) -> str:
    revision = str(lock["source_revision"])
    root = f"temporal-{revision}"
    links = (
        f"{root}/config/development.yaml -> development-sqlite.yaml",
        f"{root}/schema/elasticsearch/visibility/index_template_v7.json -> ./versioned/v14/index_template_v7.json",
    )
    return temporal_archive_symlink_assertion("/tmp/temporal-types", links)


def temporal_archive_symlink_assertion(types: str, links: tuple[str, ...]) -> str:
    quoted = " ".join(f"'{link}'" for link in links)
    return (
        'test "$(awk \'substr($1, 1, 1) == "l" { print $6 " -> " $8 }\' '
        f'{types})" = "$(printf \'%s\\n\' {quoted})"'
    )


def temporal_post_extraction_symlink_assertions(
    links: tuple[tuple[str, str, str, str], ...],
) -> str:
    return "; ".join(
        f"test \"$(readlink {path})\" = '{target}'; "
        f"test \"$(readlink -f {path})\" = '{resolved}'; "
        f"test -f {target_path}"
        for path, target, resolved, target_path in links
    )


def temporal_archive_guard_script(
    archive: str,
    paths: str,
    types: str,
    *,
    root: str,
    members: int,
    regular_bytes: int,
    symlinks: int,
    allow_symlinks: bool,
    extraction_dir: str | None = None,
    archive_links: tuple[str, ...] = (),
    links: tuple[tuple[str, str, str, str], ...] = (),
) -> str:
    """Generate the archive admission and optional extraction guard used by Temporal."""
    commands = [
        "set -eux",
        temporal_archive_path_admission(archive, paths, root=root, members=members),
        temporal_source_type_admission(
            archive,
            types,
            members=members,
            regular_bytes=regular_bytes,
            symlinks=symlinks,
            allow_symlinks=allow_symlinks,
        ),
    ]
    if archive_links:
        commands.append(temporal_archive_symlink_assertion(types, archive_links))
    if extraction_dir is not None:
        commands.extend(
            [
                f"test ! -e {extraction_dir}",
                f"mkdir {extraction_dir}",
                f"tar -xzf {archive} -C {extraction_dir} --strip-components=1",
            ]
        )
        if links:
            commands.append(temporal_post_extraction_symlink_assertions(links))
    return "; ".join(commands)


def temporal_module_assertions(binary: str, lock: dict[str, object]) -> str:
    return (
        f"go version -m {binary} | grep -F 'go{lock['go_version']}'; "
        f"go version -m {binary} | grep -F 'golang.org/x/net' | grep -F 'v{lock['x_net_version']}' | "
        "grep -F 'h1:Rw8j/hFzGvJUZwNBXnAtf5sVDVt+65SK2C7IxCxZt5o='; "
        f"go version -m {binary} | grep -F 'golang.org/x/text' | grep -F 'v{lock['x_text_version']}' | "
        "grep -F 'h1:UbZz4pLOvn600D6Oh6GGEI6VAmndrEBLv8/6BEXzyus='; "
        f"go version -m {binary} | grep -F 'google.golang.org/grpc' | grep -F 'v{lock['grpc_version']}' | "
        "grep -F 'h1:NnAxzGRA0677vCa4BUkOAnO5+FfQqVl9iUXeD0IqcGE='"
    )


def expected_temporal_server_build_run(temporal: dict[str, object]) -> str:
    archive_url = str(temporal["source_archive_url"])
    archive_sha = str(temporal["source_archive_sha256"])
    source_license_sha = str(temporal["source_license_sha256"])
    source_go_mod_sha = str(temporal["source_go_mod_sha256"])
    source_go_sum_sha = str(temporal["source_go_sum_sha256"])
    patched_go_mod_sha = str(temporal["patched_go_mod_sha256"])
    patched_go_sum_sha = str(temporal["patched_go_sum_sha256"])
    entrypoint_sha = str(temporal["entrypoint_sha256"])
    version = str(temporal["version"])
    admission = temporal_archive_path_admission(
        "/tmp/temporal.tar.gz",
        "/tmp/temporal-paths",
        root=f"temporal-{temporal['source_revision']}",
        members=int(temporal["source_archive_members"]),
    )
    types = temporal_source_type_admission(
        "/tmp/temporal.tar.gz",
        "/tmp/temporal-types",
        members=int(temporal["source_archive_members"]),
        regular_bytes=int(temporal["source_archive_regular_bytes"]),
        symlinks=int(temporal["source_archive_symlinks"]),
        allow_symlinks=True,
    )
    return (
        "set -eux; "
        f"wget -O /tmp/temporal.tar.gz '{archive_url}'; "
        f"echo '{archive_sha}  /tmp/temporal.tar.gz' | sha256sum -c -; "
        f"{admission}; "
        f"{types}; "
        f"{temporal_safe_symlink_assertion(temporal)}; "
        "test ! -e /tmp/temporal; "
        "mkdir /tmp/temporal; "
        "mkdir -p /out/bin /out/licenses; "
        "tar -xzf /tmp/temporal.tar.gz -C /tmp/temporal --strip-components=1; "
        "cd /tmp/temporal; "
        "test \"$(readlink config/development.yaml)\" = 'development-sqlite.yaml'; "
        "test \"$(readlink -f config/development.yaml)\" = '/tmp/temporal/config/development-sqlite.yaml'; "
        "test -f config/development-sqlite.yaml; "
        "test \"$(readlink schema/elasticsearch/visibility/index_template_v7.json)\" = './versioned/v14/index_template_v7.json'; "
        "test \"$(readlink -f schema/elasticsearch/visibility/index_template_v7.json)\" = '/tmp/temporal/schema/elasticsearch/visibility/versioned/v14/index_template_v7.json'; "
        "test -f schema/elasticsearch/visibility/versioned/v14/index_template_v7.json; "
        f"echo '{source_license_sha}  LICENSE' | sha256sum -c -; "
        f"echo '{source_go_mod_sha}  go.mod' | sha256sum -c -; "
        f"echo '{source_go_sum_sha}  go.sum' | sha256sum -c -; "
        f"echo '{entrypoint_sha}  docker/scripts/sh/entrypoint.sh' | sha256sum -c -; "
        f"GOTOOLCHAIN=local go mod edit -require=golang.org/x/net@v{temporal['x_net_version']} "
        f"-require=golang.org/x/text@v{temporal['x_text_version']} "
        f"-require=google.golang.org/grpc@v{temporal['grpc_version']}; "
        "GOTOOLCHAIN=local go mod tidy; "
        "GOTOOLCHAIN=local go mod download; "
        "GOTOOLCHAIN=local go mod verify; "
        f"echo '{patched_go_mod_sha}  go.mod' | sha256sum -c -; "
        f"echo '{patched_go_sum_sha}  go.sum' | sha256sum -c -; "
        f"CGO_ENABLED=0 GOMAXPROCS=2 GOTOOLCHAIN=local go build -p=2 -buildvcs=false -trimpath "
        f"-ldflags '-s -w' -o /out/bin/temporal-server ./cmd/server; "
        f"test \"$(/out/bin/temporal-server --version)\" = 'temporal version {version}'; "
        f"{temporal_module_assertions('/out/bin/temporal-server', temporal)}; "
        "install -m 0555 docker/scripts/sh/entrypoint.sh /out/entrypoint.sh; "
        "install -m 0444 LICENSE /out/licenses/temporal-LICENSE"
    )


def expected_temporal_admin_build_run(temporal: dict[str, object], cli: dict[str, object]) -> str:
    archive_url = str(temporal["source_archive_url"])
    archive_sha = str(temporal["source_archive_sha256"])
    source_license_sha = str(temporal["source_license_sha256"])
    source_go_mod_sha = str(temporal["source_go_mod_sha256"])
    source_go_sum_sha = str(temporal["source_go_sum_sha256"])
    patched_go_mod_sha = str(temporal["patched_go_mod_sha256"])
    patched_go_sum_sha = str(temporal["patched_go_sum_sha256"])
    cli_archive_url = str(cli["source_archive_url"])
    cli_archive_sha = str(cli["source_archive_sha256"])
    cli_license_sha = str(cli["source_license_sha256"])
    cli_go_mod_sha = str(cli["source_go_mod_sha256"])
    cli_go_sum_sha = str(cli["source_go_sum_sha256"])
    cli_patched_go_mod_sha = str(cli["patched_go_mod_sha256"])
    cli_patched_go_sum_sha = str(cli["patched_go_sum_sha256"])
    temporal_admission = temporal_archive_path_admission(
        "/tmp/temporal.tar.gz",
        "/tmp/temporal-paths",
        root=f"temporal-{temporal['source_revision']}",
        members=int(temporal["source_archive_members"]),
    )
    temporal_types = temporal_source_type_admission(
        "/tmp/temporal.tar.gz",
        "/tmp/temporal-types",
        members=int(temporal["source_archive_members"]),
        regular_bytes=int(temporal["source_archive_regular_bytes"]),
        symlinks=int(temporal["source_archive_symlinks"]),
        allow_symlinks=True,
    )
    cli_admission = temporal_archive_path_admission(
        "/tmp/temporal-cli.tar.gz",
        "/tmp/temporal-cli-paths",
        root=f"cli-{cli['source_revision']}",
        members=int(cli["source_archive_members"]),
    )
    cli_types = temporal_source_type_admission(
        "/tmp/temporal-cli.tar.gz",
        "/tmp/temporal-cli-types",
        members=int(cli["source_archive_members"]),
        regular_bytes=int(cli["source_archive_regular_bytes"]),
        symlinks=int(cli["source_archive_symlinks"]),
        allow_symlinks=False,
    )
    version = str(cli["version"])
    server_version = str(temporal["version"])
    return (
        "set -eux; "
        f"wget -O /tmp/temporal.tar.gz '{archive_url}'; "
        f"echo '{archive_sha}  /tmp/temporal.tar.gz' | sha256sum -c -; "
        f"{temporal_admission}; "
        f"{temporal_types}; "
        f"{temporal_safe_symlink_assertion(temporal)}; "
        "test ! -e /tmp/temporal; "
        "mkdir /tmp/temporal; "
        "mkdir -p /out/bin /out/licenses; "
        "tar -xzf /tmp/temporal.tar.gz -C /tmp/temporal --strip-components=1; "
        "cd /tmp/temporal; "
        "test \"$(readlink config/development.yaml)\" = 'development-sqlite.yaml'; "
        "test \"$(readlink -f config/development.yaml)\" = '/tmp/temporal/config/development-sqlite.yaml'; "
        "test -f config/development-sqlite.yaml; "
        "test \"$(readlink schema/elasticsearch/visibility/index_template_v7.json)\" = './versioned/v14/index_template_v7.json'; "
        "test \"$(readlink -f schema/elasticsearch/visibility/index_template_v7.json)\" = '/tmp/temporal/schema/elasticsearch/visibility/versioned/v14/index_template_v7.json'; "
        "test -f schema/elasticsearch/visibility/versioned/v14/index_template_v7.json; "
        f"echo '{source_license_sha}  LICENSE' | sha256sum -c -; "
        f"echo '{source_go_mod_sha}  go.mod' | sha256sum -c -; "
        f"echo '{source_go_sum_sha}  go.sum' | sha256sum -c -; "
        f"GOTOOLCHAIN=local go mod edit -require=golang.org/x/net@v{temporal['x_net_version']} "
        f"-require=golang.org/x/text@v{temporal['x_text_version']} "
        f"-require=google.golang.org/grpc@v{temporal['grpc_version']}; "
        "GOTOOLCHAIN=local go mod tidy; "
        "GOTOOLCHAIN=local go mod download; "
        "GOTOOLCHAIN=local go mod verify; "
        f"echo '{patched_go_mod_sha}  go.mod' | sha256sum -c -; "
        f"echo '{patched_go_sum_sha}  go.sum' | sha256sum -c -; "
        "for pair in temporal-cassandra-tool:./cmd/tools/cassandra "
        "temporal-sql-tool:./cmd/tools/sql temporal-elasticsearch-tool:./cmd/tools/elasticsearch "
        'tdbg:./cmd/tools/tdbg; do name="${pair%%:*}"; package="${pair#*:}"; '
        "CGO_ENABLED=0 GOMAXPROCS=2 GOTOOLCHAIN=local go build -p=2 -buildvcs=false -trimpath "
        '-ldflags \'-s -w\' -o "/out/bin/$name" "$package"; done; '
        "cp -R schema /out/schema; "
        f"install -m 0444 LICENSE /out/licenses/temporal-LICENSE; "
        f"wget -O /tmp/temporal-cli.tar.gz '{cli_archive_url}'; "
        f"echo '{cli_archive_sha}  /tmp/temporal-cli.tar.gz' | sha256sum -c -; "
        f"{cli_admission}; "
        f"{cli_types}; "
        "test ! -e /tmp/temporal-cli; "
        "mkdir /tmp/temporal-cli; "
        "tar -xzf /tmp/temporal-cli.tar.gz -C /tmp/temporal-cli --strip-components=1; "
        "cd /tmp/temporal-cli; "
        f"echo '{cli_license_sha}  LICENSE' | sha256sum -c -; "
        f"echo '{cli_go_mod_sha}  go.mod' | sha256sum -c -; "
        f"echo '{cli_go_sum_sha}  go.sum' | sha256sum -c -; "
        f"GOTOOLCHAIN=local go mod edit -require=golang.org/x/net@v{cli['x_net_version']} "
        f"-require=golang.org/x/text@v{cli['x_text_version']} "
        f"-require=google.golang.org/grpc@v{cli['grpc_version']}; "
        "GOTOOLCHAIN=local go mod tidy; "
        "GOTOOLCHAIN=local go mod download; "
        "GOTOOLCHAIN=local go mod verify; "
        f"echo '{cli_patched_go_mod_sha}  go.mod' | sha256sum -c -; "
        f"echo '{cli_patched_go_sum_sha}  go.sum' | sha256sum -c -; "
        "CGO_ENABLED=0 GOMAXPROCS=2 GOTOOLCHAIN=local go build -p=2 -buildvcs=false -trimpath "
        f"-ldflags '-s -w -X github.com/temporalio/cli/internal/temporalcli.Version={version}' "
        "-o /out/bin/temporal ./cmd/temporal; "
        f'test "$(/out/bin/temporal --version)" = \'temporal version {version} '
        f"(Server {server_version}, UI 2.49.1)'; "
        "install -m 0444 LICENSE /out/licenses/temporal-cli-LICENSE; "
        "for binary in /out/bin/*; do "
        f"{temporal_module_assertions(chr(34) + '$binary' + chr(34), temporal)}; done"
    )


def expected_temporal_server_instructions(versions: dict[str, object]) -> list[tuple[str, str]]:
    containers = versions["containers"]
    temporal = versions["temporal"]
    runtime = temporal["runtime_packages"]
    return [
        ("FROM", f"{containers['go_1_26_7_alpine_3_24']['reference']} AS build"),
        ("WORKDIR", "/src"),
        ("RUN", expected_temporal_server_build_run(temporal)),
        ("FROM", str(containers["alpine_3_23_5"]["reference"])),
        (
            "LABEL",
            'org.opencontainers.image.title="Engram Temporal Server" '
            'org.opencontainers.image.description="Source-rebuilt Temporal server for Engram local Compose" '
            'org.opencontainers.image.url="https://temporal.io" '
            'org.opencontainers.image.source="https://github.com/temporalio/temporal" '
            'org.opencontainers.image.vendor="Temporal Technologies Inc." '
            'org.opencontainers.image.licenses="NOASSERTION" '
            'org.opencontainers.image.version="1.31.2"',
        ),
        (
            "RUN",
            "apk add --no-cache "
            f"ca-certificates={runtime['ca_certificates']} "
            f"tzdata={runtime['tzdata']} zlib={runtime['zlib']} && "
            "addgroup -S -g 1000 temporal && "
            "adduser -S -D -H -h /nonexistent -u 1000 -G temporal temporal && "
            "install -d -o temporal -g temporal -m 0755 /etc/temporal",
        ),
        ("COPY", "--from=build /out/bin/temporal-server /usr/local/bin/temporal-server"),
        ("COPY", "--from=build /out/entrypoint.sh /etc/temporal/entrypoint.sh"),
        (
            "COPY",
            "--from=build /out/licenses/temporal-LICENSE /usr/share/licenses/temporal/LICENSE",
        ),
        ("WORKDIR", "/etc/temporal"),
        ("USER", "1000:1000"),
        ("EXPOSE", "7233 7234 7235 7236 6933 6934 6935 6936"),
        ("CMD", '["/etc/temporal/entrypoint.sh"]'),
    ]


def expected_temporal_admin_instructions(versions: dict[str, object]) -> list[tuple[str, str]]:
    containers = versions["containers"]
    temporal = versions["temporal"]
    cli = versions["temporal_cli"]
    runtime = temporal["runtime_packages"]
    return [
        ("FROM", f"{containers['go_1_26_7_alpine_3_24']['reference']} AS build"),
        ("WORKDIR", "/src"),
        ("RUN", expected_temporal_admin_build_run(temporal, cli)),
        ("FROM", str(containers["alpine_3_23_5"]["reference"])),
        (
            "LABEL",
            'org.opencontainers.image.title="Engram Temporal Admin Tools" '
            'org.opencontainers.image.description="Source-rebuilt Temporal admin tools for Engram local Compose" '
            'org.opencontainers.image.url="https://temporal.io" '
            'org.opencontainers.image.source="https://github.com/temporalio/temporal" '
            'org.opencontainers.image.vendor="Temporal Technologies Inc." '
            'org.opencontainers.image.licenses="NOASSERTION" '
            'org.opencontainers.image.version="1.31.2"',
        ),
        (
            "RUN",
            "apk add --no-cache "
            f"ca-certificates={runtime['ca_certificates']} "
            f"tzdata={runtime['tzdata']} zlib={runtime['zlib']} && "
            "addgroup -S -g 1000 temporal && "
            "adduser -S -D -H -h /nonexistent -u 1000 -G temporal temporal",
        ),
        ("COPY", "--from=build /out/bin /usr/local/bin"),
        ("COPY", "--from=build /out/schema /etc/temporal/schema"),
        (
            "COPY",
            "--from=build /out/licenses/temporal-LICENSE /usr/share/licenses/temporal/LICENSE",
        ),
        (
            "COPY",
            "--from=build /out/licenses/temporal-cli-LICENSE /usr/share/licenses/temporal-cli/LICENSE",
        ),
        ("USER", "1000:1000"),
        ("CMD", '["sh", "-c", "trap exit INT HUP TERM; sleep infinity"]'),
    ]


def _temporal_lock_hash_failures(lock: dict[str, object], prefix: str) -> list[str]:
    failures: list[str] = []
    for field in (
        "source_archive_sha256",
        "source_license_sha256",
        "source_go_mod_sha256",
        "source_go_sum_sha256",
        "patched_go_mod_sha256",
        "patched_go_sum_sha256",
    ):
        if re.fullmatch(r"[0-9a-f]{64}", str(lock.get(field))) is None:
            failures.append(f"Temporal {prefix} {field} is malformed")
    return failures


def verify_temporal_dockerfile(versions: dict[str, object], root: Path = ROOT) -> list[str]:
    failures: list[str] = []
    try:
        containers = versions["containers"]
        temporal = versions["temporal"]
        cli = versions["temporal_cli"]
    except (KeyError, TypeError):
        return ["Temporal source rebuild lock is incomplete"]
    if temporal != TEMPORAL_REVIEWED_LOCK:
        failures.append("Temporal server source provenance differs from the reviewed lock")
    if cli != TEMPORAL_CLI_REVIEWED_LOCK:
        failures.append("Temporal CLI source provenance differs from the reviewed lock")
    for name, expected_container in TEMPORAL_REVIEWED_CONTAINERS.items():
        if containers.get(name) != expected_container:
            failures.append(f"Temporal {name} image identity differs from the reviewed lock")
    for prefix, lock in (("server", temporal), ("CLI", cli)):
        revision = lock.get("source_revision")
        if not isinstance(revision, str) or re.fullmatch(r"[0-9a-f]{40}", revision) is None:
            failures.append(f"Temporal {prefix} source revision is not an immutable Git commit")
        repository = "temporal" if prefix == "server" else "cli"
        expected_url = f"https://codeload.github.com/temporalio/{repository}/tar.gz/{revision}"
        if lock.get("source_archive_url") != expected_url:
            failures.append(
                f"Temporal {prefix} source archive URL differs from its immutable revision"
            )
        failures.extend(_temporal_lock_hash_failures(lock, prefix))
    if temporal.get("go_version") != "1.26.7" or cli.get("go_version") != "1.26.7":
        failures.append("Temporal source builds must use the reviewed Go 1.26.7 toolchain")
    for prefix, lock in (("server", temporal), ("CLI", cli)):
        for field in ("x_net_version", "x_text_version", "grpc_version"):
            if lock.get(field) not in {"0.56.0", "0.39.0", "1.82.1"}:
                failures.append(f"Temporal {prefix} {field} is below the reviewed minimum")

    contracts = (
        (
            "server",
            root / "deploy/compose/temporal/server.Dockerfile",
            expected_temporal_server_instructions,
            root / "deploy/compose/temporal/server.Dockerfile.dockerignore",
            TEMPORAL_SERVER_CONTEXT_ALLOWLIST,
        ),
        (
            "admin-tools",
            root / "deploy/compose/temporal/admin-tools.Dockerfile",
            expected_temporal_admin_instructions,
            root / "deploy/compose/temporal/admin-tools.Dockerfile.dockerignore",
            TEMPORAL_ADMIN_CONTEXT_ALLOWLIST,
        ),
    )
    for name, dockerfile, expected_builder, ignore_file, allowlist in contracts:
        try:
            source = dockerfile.read_text()
            actual = dockerfile_instructions(source)
            expected = expected_builder(versions)
        except (OSError, KeyError, TypeError) as error:
            failures.append(f"Temporal {name} Dockerfile contract is unreadable: {error}")
            continue
        if actual != expected:
            failures.append(
                f"Temporal {name} Dockerfile instruction sequence differs from the audited program"
            )
        if any(line.lstrip().lower().startswith("# syntax=") for line in source.splitlines()):
            failures.append(
                f"Temporal {name} Dockerfile must not select a caller-controlled syntax frontend"
            )
        if "FROM docker.io/temporalio/" in source:
            failures.append(
                f"Temporal {name} Dockerfile must not ingest an official Temporal image stage"
            )
        if "COPY --from=upstream" in source or "releases/download" in source:
            failures.append(
                f"Temporal {name} Dockerfile must not ingest a released Temporal binary or stage"
            )
        if not ignore_file.is_file():
            failures.append(f"Temporal {name} build context has no Dockerfile-specific allowlist")
        else:
            active_patterns = [
                line.strip()
                for line in ignore_file.read_text().splitlines()
                if line.strip() and not line.lstrip().startswith("#")
            ]
            if active_patterns != allowlist:
                failures.append(
                    f"Temporal {name} Dockerfile context allowlist differs from the exact policy"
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


def verify_grafana_dockerfile(versions: dict[str, object], root: Path = ROOT) -> list[str]:
    failures: list[str] = []
    try:
        containers = versions["containers"]
        grafana = versions["grafana"]
        revision = str(grafana["source_revision"])
        archive_url = str(grafana["source_archive_url"])
        archive_sha = str(grafana["source_archive_sha256"])
    except (KeyError, TypeError) as error:
        return [f"Grafana source rebuild lock is incomplete: {error}"]
    expected_fields = {
        "version",
        "source_revision",
        "source_tree",
        "release_tag",
        "release_tag_object",
        "source_archive_url",
        "source_archive_sha256",
        "source_archive_members",
        "source_archive_regular_bytes",
        "source_archive_symlinks",
        "source_license_sha256",
        "source_licensing_sha256",
        "source_notice_sha256",
        "source_go_mod_sha256",
        "source_go_sum_sha256",
        "source_go_work_sha256",
        "source_go_work_sum_sha256",
        "source_package_json_sha256",
        "source_yarn_lock_sha256",
        "source_yarnrc_sha256",
        "source_yarn_cjs_sha256",
        "source_sample_ini_sha256",
        "source_webpack_config_sha256",
        "patched_webpack_config_sha256",
        "dockerfile_instructions_sha256",
        "source_go_graph_sha256",
        "source_go_graph_module_count",
        "source_go_workspace_module_count",
        "source_go_graph_edge_count",
        "source_yarn_descriptor_count",
        "source_yarn_checksum_count",
        "tempo_module_version",
        "tempo_source_revision",
        "tempo_query_limit_fix_revision",
        "tempo_ssec_fix_revision",
        "tempo_vex_document",
        "tempo_vex_sha256",
        "tempo_vex_issued_at",
        "go_version",
        "node_version",
        "yarn_version",
        "source_date_epoch",
        "build_branch",
        "build_packages",
        "runtime_packages",
    }
    if set(grafana) != expected_fields:
        failures.append("Grafana source provenance fields differ from the exact lock schema")
    if re.fullmatch(r"[0-9a-f]{40}", revision) is None:
        failures.append("Grafana source revision is not an immutable Git commit")
    if archive_url != f"https://codeload.github.com/grafana/grafana/tar.gz/{revision}":
        failures.append("Grafana source archive URL differs from its immutable revision")
    for field, value in grafana.items():
        if field.endswith("_sha256") and (
            not isinstance(value, str) or re.fullmatch(r"[0-9a-f]{64}", value) is None
        ):
            failures.append(f"Grafana {field} is not a SHA-256 digest")
    if not grafana["tempo_source_revision"].startswith(
        grafana["tempo_module_version"].rsplit("-", 1)[1]
    ):
        failures.append("Grafana Tempo module version differs from its exact source revision")
    vex_path = root / str(grafana["tempo_vex_document"])
    try:
        vex_sha = hashlib.sha256(vex_path.read_bytes()).hexdigest()
    except OSError as error:
        failures.append(f"Grafana OpenVEX document is unreadable: {error}")
    else:
        if vex_sha != grafana["tempo_vex_sha256"]:
            failures.append("Grafana OpenVEX document differs from its exact SHA-256 lock")
    for name, expected_container in GRAFANA_REVIEWED_CONTAINERS.items():
        if containers.get(name) != expected_container:
            failures.append(f"Grafana {name} image identity differs from the reviewed lock")

    dockerfile = root / "deploy/compose/grafana/Dockerfile"
    try:
        source = dockerfile.read_text()
    except OSError as error:
        return [f"Grafana Dockerfile contract is unreadable: {error}"]
    if re.search(r"(?im)^\s*#\s*(?:syntax|escape)\s*=", source):
        failures.append("Grafana Dockerfile parser directives are forbidden")
    instructions = dockerfile_instructions(source)
    instruction_receipt = dockerfile_instructions_sha256(source)
    if instruction_receipt != grafana["dockerfile_instructions_sha256"]:
        failures.append("Grafana Dockerfile instruction sequence differs from the exact lock")
    from_values = [value for keyword, value in instructions if keyword == "FROM"]
    expected_from = [
        f"{containers['go_1_26_7_alpine_3_24']['reference']} AS source",
        "source AS go-build",
        f"{containers['node_24_19_0_alpine_3_23']['reference']} AS js-build",
        str(containers["alpine_3_23_5"]["reference"]),
    ]
    if from_values != expected_from:
        failures.append("Grafana Dockerfile stages differ from the reviewed source-build bases")
    build_metadata = (
        f"-X main.version={grafana['version']} "
        f"-X main.commit={revision} "
        f"-X main.buildBranch={grafana['build_branch']} "
        f"-X main.buildstamp={grafana['source_date_epoch']}'"
    )
    if build_metadata not in source:
        failures.append("Grafana build metadata differs from the provenance lock")
    build_packages = grafana["build_packages"]
    expected_build_packages = (
        "apk add --no-cache "
        f"build-base={build_packages['build_base']} "
        f"make={build_packages['make']} python3={build_packages['python']}"
    )
    if expected_build_packages not in source:
        failures.append("Grafana build package pins differ from the provenance lock")
    required_fragments = (
        f"wget -O /tmp/grafana.tar.gz '{archive_url}'",
        f"echo '{archive_sha}  /tmp/grafana.tar.gz' | sha256sum -c -",
        f"root='grafana-{revision}'",
        f"NR != {grafana['source_archive_members']}",
        f"regular_bytes != {grafana['source_archive_regular_bytes']}",
        f"symlinks != {grafana['source_archive_symlinks']}",
        'if (type != "-" && type != "d" && type != "l") exit 1',
        "GOTOOLCHAIN=local go mod verify",
        "CGO_ENABLED=0 GOMAXPROCS=2 GOTOOLCHAIN=local go build",
        "-buildvcs=false -trimpath -tags oss",
        f"test \"$(node --version)\" = 'v{grafana['node_version']}'",
        f"test \"$(node .yarn/releases/yarn-{grafana['yarn_version']}.cjs --version)\" = '{grafana['yarn_version']}'",
        "node .yarn/releases/yarn-4.15.0.cjs install --immutable",
        "new CssMinimizerPlugin({ parallel: false })",
        "node .yarn/releases/yarn-4.15.0.cjs build",
        "test -z \"$(find public/build -type f -name '*.map' -print -quit)\"",
        "install -d -o root -g root -m 0555 /usr/share/grafana/data/plugins-bundled",
        'org.opencontainers.image.licenses="NOASSERTION"',
        "USER 472:0",
        'ENTRYPOINT ["/usr/share/grafana/bin/grafana"]',
        'CMD ["server", "--homepath=/usr/share/grafana", "--config=/etc/grafana/grafana.ini"]',
    )
    for fragment in required_fragments:
        if fragment not in source:
            failures.append(f"Grafana Dockerfile lacks reviewed fragment {fragment!r}")
    for field, path in (
        ("source_license_sha256", "LICENSE"),
        ("source_licensing_sha256", "LICENSING.md"),
        ("source_notice_sha256", "NOTICE.md"),
        ("source_go_mod_sha256", "go.mod"),
        ("source_go_sum_sha256", "go.sum"),
        ("source_go_work_sha256", "go.work"),
        ("source_go_work_sum_sha256", "go.work.sum"),
        ("source_package_json_sha256", "package.json"),
        ("source_yarn_lock_sha256", "yarn.lock"),
        ("source_yarnrc_sha256", ".yarnrc.yml"),
        ("source_yarn_cjs_sha256", ".yarn/releases/yarn-4.15.0.cjs"),
        ("source_sample_ini_sha256", "conf/sample.ini"),
        ("source_webpack_config_sha256", "scripts/webpack/webpack.prod.ts"),
        ("patched_webpack_config_sha256", "scripts/webpack/webpack.prod.ts"),
    ):
        if f"{grafana[field]}  {path}" not in source:
            failures.append(f"Grafana Dockerfile does not bind {field}")
    lowered = source.lower()
    for forbidden in (
        "from docker.io/grafana/",
        "gf_install_plugins",
        "gf_plugins_preinstall",
        "grafana_tgz",
        "trivy:ignore",
        "curl ",
    ):
        if forbidden in lowered:
            failures.append(f"Grafana Dockerfile contains forbidden {forbidden!r}")
    if re.search(r"^\s*ARG\s+", source, re.MULTILINE | re.IGNORECASE):
        failures.append("Grafana build locks must not be caller-overridable arguments")
    ignore_file = root / "deploy/compose/grafana/Dockerfile.dockerignore"
    if not ignore_file.is_file():
        failures.append("Grafana build context has no Dockerfile-specific allowlist")
    else:
        active_patterns = [
            line.strip()
            for line in ignore_file.read_text().splitlines()
            if line.strip() and not line.lstrip().startswith("#")
        ]
        if active_patterns != GRAFANA_CONTEXT_ALLOWLIST:
            failures.append("Grafana Dockerfile context allowlist differs from the exact policy")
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

    try:
        versions = load_versions_lock(
            ROOT / "versions.lock",
            required_tables=(
                "compose",
                "containers",
                "database",
                "grafana",
                "nats",
                "otel",
                "temporal",
                "temporal_cli",
            ),
            mapping_entry_tables=("containers",),
            mapping_entry_string_fields=("reference", "index_digest"),
            mapping_entry_platform_digest_fields=("platform_digests",),
        )
    except VersionsLockError as error:
        print(f"FAIL: {error}", file=sys.stderr)
        return 1
    containers = versions["containers"]

    failures = scan_dockerfiles()
    failures.extend(verify_database_dockerfile(versions))
    failures.extend(verify_ros_dockerfile(versions))
    failures.extend(verify_migrator_dockerfile(versions))
    failures.extend(verify_nats_dockerfile(versions))
    failures.extend(verify_otel_dockerfile(versions))
    failures.extend(verify_temporal_dockerfile(versions))
    failures.extend(verify_grafana_dockerfile(versions))
    failures.extend(verify_m0_011_receipt_manifest())
    failures.extend(verify_m0_011_nats_receipt_manifest())
    failures.extend(verify_m0_011_otel_receipt_manifest())
    failures.extend(verify_m0_011_otel_minimal_receipt_manifest())
    failures.extend(verify_m0_011_temporal_receipt_manifest())
    failures.extend(verify_m0_011_grafana_vex_receipt_manifest())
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
