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


def verify_receipt_source_inputs(source_inputs: object, source_files: object) -> list[str]:
    failures: list[str] = []
    if not isinstance(source_inputs, dict) or set(source_inputs) != set(M0_011_SOURCE_INPUTS):
        failures.append("M0-011 container receipt source input set differs from the required set")
        return failures
    if not isinstance(source_files, dict) or set(source_files) != set(M0_011_SOURCE_INPUTS):
        failures.append("M0-011 container receipt source files differ from the required set")
        return failures
    for path in M0_011_SOURCE_INPUTS:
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


def verify_m0_011_receipt_manifest(root: Path = ROOT) -> list[str]:
    path = root / "docs/security/receipts/M0-011-util-linux-arm64.json"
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
            for source_path in M0_011_SOURCE_INPUTS
        }
    except (OSError, subprocess.CalledProcessError) as error:
        return [f"M0-011 container receipt source commit is unavailable: {error}"]
    failures: list[str] = []
    if tree != source_tree:
        failures.append("M0-011 container receipt source tree differs from its commit")
    failures.extend(verify_receipt_source_inputs(source_inputs, source_files))
    policy_bytes = source_files["config/container-vulnerability-policy.json"]
    try:
        policy = json.loads(policy_bytes)
    except json.JSONDecodeError as error:
        failures.append(f"M0-011 source-bound container policy is invalid JSON: {error}")
        return failures
    failures.extend(verify_receipt_scan_references(receipt, policy))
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
    failures.extend(verify_m0_011_receipt_manifest())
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
