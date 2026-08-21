#!/usr/bin/env python3
"""Fail closed on a checksum-bound Go source/license provenance manifest."""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import subprocess
import sys
import tarfile
import tempfile
from urllib.parse import urlparse

import check_dependency_licenses


ROOT = Path(__file__).resolve().parents[1]
SHA256 = re.compile(r"[0-9a-f]{64}")
GIT_COMMIT = re.compile(r"[0-9a-f]{40}")
GO_SUM = re.compile(r"h1:[A-Za-z0-9+/]{43}=")
LICENSE_POLICY_PATH = "config/license-policy.json"
NATS_DOCKERFILE_PATH = "deploy/compose/nats/Dockerfile"
GO_PROXY = "https://proxy.golang.org"
MAX_ARCHIVE_MEMBERS = 10_000
MAX_ARCHIVE_REGULAR_BYTES = 512 * 1024 * 1024
REQUIRED_DENIED_LICENSE_PREFIXES = {
    "AGPL-",
    "BUSL-",
    "Elastic-",
    "GPL-",
    "LGPL-",
    "SSPL-",
}


class ProvenanceError(RuntimeError):
    """The manifest cannot prove its declared source/license contract."""


@dataclass(frozen=True)
class GoReplayContext:
    runner: str
    source_root: Path
    module_cache: Path
    source: dict[str, object]


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def require_mapping(value: object, label: str) -> dict[str, object]:
    if not isinstance(value, dict) or not all(isinstance(key, str) for key in value):
        raise ProvenanceError(f"{label} must be an object with string keys")
    return value


def require_list(value: object, label: str) -> list[object]:
    if not isinstance(value, list):
        raise ProvenanceError(f"{label} must be an array")
    return value


def require_exact_keys(value: dict[str, object], keys: set[str], label: str) -> None:
    actual = set(value)
    if actual != keys:
        raise ProvenanceError(
            f"{label} fields differ: missing={sorted(keys - actual)}, "
            f"unexpected={sorted(actual - keys)}"
        )


def require_text(value: object, label: str) -> str:
    if not isinstance(value, str) or not value.strip() or value != value.strip():
        raise ProvenanceError(f"{label} must be non-empty trimmed text")
    return value


def require_positive_integer(value: object, label: str) -> int:
    if type(value) is not int or value <= 0:
        raise ProvenanceError(f"{label} must be a positive integer")
    return value


def require_sha256(value: object, label: str) -> str:
    text = require_text(value, label)
    if SHA256.fullmatch(text) is None:
        raise ProvenanceError(f"{label} must be a lowercase SHA-256")
    return text


def require_https(value: object, label: str) -> str:
    text = require_text(value, label)
    parsed = urlparse(text)
    if parsed.scheme != "https" or not parsed.netloc or parsed.username or parsed.password:
        raise ProvenanceError(f"{label} must be an HTTPS URL without credentials")
    return text


def require_relative(value: object, label: str) -> str:
    text = require_text(value, label)
    path = PurePosixPath(text)
    if path.is_absolute() or any(part in {"", ".", ".."} for part in path.parts):
        raise ProvenanceError(f"{label} must be a rooted, traversal-free relative path")
    return text


def require_regular_file(path: Path, label: str) -> None:
    try:
        mode = path.stat(follow_symlinks=False).st_mode
    except OSError as error:
        raise ProvenanceError(f"cannot inspect {label}: {error}") from error
    if not stat.S_ISREG(mode):
        raise ProvenanceError(f"{label} must be a regular non-symlink file")


def expected_source_repository(module_path: str) -> str:
    parts = module_path.split("/")
    if len(parts) >= 3 and parts[0] == "github.com":
        return "https://" + "/".join(parts[:3])
    if len(parts) >= 3 and parts[:2] == ["golang.org", "x"]:
        return f"https://go.googlesource.com/{parts[2]}"
    raise ProvenanceError(f"module source mapping is unsupported: {module_path}")


def validate_license_policy(policy: object) -> dict[str, object]:
    value = require_mapping(policy, "license policy")
    require_exact_keys(
        value,
        {
            "schema_version",
            "policy_scope",
            "allowed_spdx_identifiers",
            "allowed_spdx_exceptions",
            "denied_spdx_prefixes",
            "artifact_intake",
            "notes",
        },
        "license policy",
    )
    if type(value["schema_version"]) is not int or value["schema_version"] != 1:
        raise ProvenanceError("license policy schema_version must equal integer 1")
    require_text(value["policy_scope"], "license policy.policy_scope")
    for field in (
        "allowed_spdx_identifiers",
        "allowed_spdx_exceptions",
        "denied_spdx_prefixes",
        "notes",
    ):
        entries = require_list(value[field], f"license policy.{field}")
        if not entries or not all(
            isinstance(item, str) and item.strip() == item for item in entries
        ):
            raise ProvenanceError(f"license policy.{field} must contain non-empty strings")
        if field != "notes" and entries != sorted(set(entries)):
            raise ProvenanceError(f"license policy.{field} must be sorted and unique")
    denied = set(value["denied_spdx_prefixes"])
    if not REQUIRED_DENIED_LICENSE_PREFIXES.issubset(denied):
        raise ProvenanceError("license policy omits a required denied SPDX family")
    allowed = set(value["allowed_spdx_identifiers"])
    if any(identifier.startswith(tuple(denied)) for identifier in allowed):
        raise ProvenanceError("license policy allows an explicitly denied SPDX family")
    intake = require_mapping(value["artifact_intake"], "license policy.artifact_intake")
    if set(intake) != {"model_weights", "plugins"}:
        raise ProvenanceError("license policy artifact intake classes differ")
    return value


def validate_nats_dockerfile(
    root: Path,
    source: dict[str, object],
    build: dict[str, object],
    root_module: dict[str, object],
) -> None:
    path = root / NATS_DOCKERFILE_PATH
    require_regular_file(path, "NATS Dockerfile")
    try:
        dockerfile = path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as error:
        raise ProvenanceError(f"cannot read NATS Dockerfile: {error}") from error
    module_path = str(root_module["path"])
    revision = str(source["revision"])
    version = str(root_module["version"])
    expected_ldflags = (
        f"-s -w -X {module_path}/server.gitCommit={revision} "
        f"-X {module_path}/server.serverVersion={version}"
    )
    expected_version = f"nats-server: {version}"
    if build["ldflags"] != expected_ldflags or build["expected_version"] != expected_version:
        raise ProvenanceError("build version and ldflags must bind the NATS source identity")
    fragments = [
        f"FROM {source['builder_image']} AS build",
        f"wget -O /tmp/nats-server.tar.gz '{source['archive_url']}';",
        f"echo '{source['archive_sha256']}  /tmp/nats-server.tar.gz' | sha256sum -c -;",
        "GOTOOLCHAIN=local go mod download;",
        "GOTOOLCHAIN=local go mod verify;",
        "CGO_ENABLED=0 GOTOOLCHAIN=local go build -buildvcs=false -trimpath",
        f"-ldflags '{expected_ldflags}'",
        "-o /out/nats-server .;",
        f"test \"$(/out/nats-server --version)\" = '{expected_version}';",
        f"go version -m /out/nats-server | grep -F '{source['go_version']}';",
    ]
    missing = [fragment for fragment in fragments if dockerfile.count(fragment) != 1]
    if missing:
        raise ProvenanceError("NATS Dockerfile differs from the manifest build contract")


def validate_license_files(value: object, label: str) -> list[dict[str, object]]:
    raw_files = require_list(value, label)
    if not raw_files:
        raise ProvenanceError(f"{label} must retain at least one license file")
    files: list[dict[str, object]] = []
    for index, raw_file in enumerate(raw_files):
        item_label = f"{label}[{index}]"
        license_file = require_mapping(raw_file, item_label)
        require_exact_keys(license_file, {"path", "sha256", "spdx_expression"}, item_label)
        require_relative(license_file["path"], f"{item_label}.path")
        require_sha256(license_file["sha256"], f"{item_label}.sha256")
        require_text(license_file["spdx_expression"], f"{item_label}.spdx_expression")
        files.append(license_file)
    paths = [str(item["path"]) for item in files]
    if paths != sorted(set(paths)):
        raise ProvenanceError(f"{label} paths must be sorted and unique")
    return files


def validate_module(value: object, index: int) -> dict[str, object]:
    label = f"modules[{index}]"
    module = require_mapping(value, label)
    require_exact_keys(
        module,
        {
            "path",
            "version",
            "sum",
            "go_mod_sum",
            "info_sha256",
            "go_mod_sha256",
            "zip_sha256",
            "source_repository",
            "declared_license_expression",
            "license_files",
        },
        label,
    )
    module_path = require_text(module["path"], f"{label}.path")
    require_text(module["version"], f"{label}.version")
    for field in ("sum", "go_mod_sum"):
        checksum = require_text(module[field], f"{label}.{field}")
        if GO_SUM.fullmatch(checksum) is None:
            raise ProvenanceError(f"{label}.{field} must be a Go h1 checksum")
    for field in ("info_sha256", "go_mod_sha256", "zip_sha256"):
        require_sha256(module[field], f"{label}.{field}")
    source_repository = require_https(module["source_repository"], f"{label}.source_repository")
    if source_repository != expected_source_repository(module_path):
        raise ProvenanceError(f"{label}.source_repository differs from its module path")
    require_text(
        module["declared_license_expression"],
        f"{label}.declared_license_expression",
    )
    validate_license_files(module["license_files"], f"{label}.license_files")
    return module


def load_manifest(path: Path) -> dict[str, object]:
    try:
        manifest = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise ProvenanceError(f"cannot read provenance manifest {path}: {error}") from error
    return require_mapping(manifest, "manifest")


def validate_manifest(
    manifest: dict[str, object], root: Path, *, enforce_repository_contract: bool = True
) -> None:
    require_exact_keys(
        manifest,
        {
            "schema_version",
            "task_id",
            "artifact",
            "ecosystem",
            "scope",
            "source",
            "build",
            "repository_inputs",
            "license_policy",
            "root_module",
            "graph",
            "modules",
            "limitations",
        },
        "manifest",
    )
    if type(manifest["schema_version"]) is not int or manifest["schema_version"] != 1:
        raise ProvenanceError("manifest.schema_version must equal integer 1")
    if manifest["task_id"] != "M0-011" or manifest["ecosystem"] != "go":
        raise ProvenanceError("manifest must be the M0-011 Go provenance contract")
    require_text(manifest["artifact"], "manifest.artifact")
    require_text(manifest["scope"], "manifest.scope")

    source = require_mapping(manifest["source"], "source")
    require_exact_keys(
        source,
        {
            "repository",
            "revision",
            "archive_url",
            "archive_root",
            "archive_sha256",
            "builder_image",
            "go_version",
            "proxy",
            "sumdb",
            "files",
        },
        "source",
    )
    require_https(source["repository"], "source.repository")
    revision = require_text(source["revision"], "source.revision")
    if GIT_COMMIT.fullmatch(revision) is None:
        raise ProvenanceError("source.revision must be a full lowercase Git commit")
    archive_url = require_https(source["archive_url"], "source.archive_url")
    if revision not in archive_url:
        raise ProvenanceError("source.archive_url must name the exact source revision")
    archive_root = require_relative(source["archive_root"], "source.archive_root")
    if revision not in archive_root or "/" in archive_root:
        raise ProvenanceError("source.archive_root must be one revision-bound directory name")
    require_sha256(source["archive_sha256"], "source.archive_sha256")
    builder = require_text(source["builder_image"], "source.builder_image")
    if "@sha256:" not in builder:
        raise ProvenanceError("source.builder_image must be digest pinned")
    require_sha256(builder.rsplit("@sha256:", 1)[1], "source.builder_image digest")
    if (
        re.fullmatch(r"go1\.\d+\.\d+", require_text(source["go_version"], "source.go_version"))
        is None
    ):
        raise ProvenanceError("source.go_version must be an exact Go patch version")
    if require_text(source["proxy"], "source.proxy") != GO_PROXY:
        raise ProvenanceError(f"source.proxy must equal {GO_PROXY}")
    if require_text(source["sumdb"], "source.sumdb") != "sum.golang.org":
        raise ProvenanceError("source.sumdb must equal sum.golang.org")
    source_files = require_mapping(source["files"], "source.files")
    if set(source_files) != {"go.mod", "go.sum"}:
        raise ProvenanceError("source.files must bind exactly go.mod and go.sum")
    for relative, digest in source_files.items():
        require_relative(relative, f"source.files[{relative!r}]")
        require_sha256(digest, f"source.files[{relative!r}]")

    build = require_mapping(manifest["build"], "build")
    require_exact_keys(
        build,
        {"package", "cgo_enabled", "ldflags", "version_arguments", "expected_version"},
        "build",
    )
    if build["package"] != "." or build["cgo_enabled"] is not False:
        raise ProvenanceError("build must target the root package with CGO disabled")
    require_text(build["ldflags"], "build.ldflags")
    version_arguments = require_list(build["version_arguments"], "build.version_arguments")
    if version_arguments != ["--version"]:
        raise ProvenanceError("build.version_arguments must equal ['--version']")
    require_text(build["expected_version"], "build.expected_version")

    inputs = require_mapping(manifest["repository_inputs"], "repository_inputs")
    if set(inputs) != {NATS_DOCKERFILE_PATH}:
        raise ProvenanceError("repository_inputs must bind only the canonical NATS Dockerfile")
    for relative, digest in sorted(inputs.items()):
        safe_relative = require_relative(relative, f"repository_inputs[{relative!r}]")
        expected = require_sha256(digest, f"repository_inputs[{relative!r}]")
        path = root / safe_relative
        require_regular_file(path, f"repository input {safe_relative}")
        if sha256_file(path) != expected:
            raise ProvenanceError(f"repository input hash differs: {safe_relative}")

    policy_contract = require_mapping(manifest["license_policy"], "license_policy")
    require_exact_keys(
        policy_contract,
        {"path", "sha256", "evaluation", "legal_approval", "publication_clearance"},
        "license_policy",
    )
    policy_relative = require_relative(policy_contract["path"], "license_policy.path")
    if policy_relative != LICENSE_POLICY_PATH:
        raise ProvenanceError("license_policy.path must name the canonical repository policy")
    policy_sha = require_sha256(policy_contract["sha256"], "license_policy.sha256")
    if policy_contract["evaluation"] != "pass":
        raise ProvenanceError("license_policy.evaluation must equal pass")
    if policy_contract["legal_approval"] != "not_claimed":
        raise ProvenanceError("license_policy.legal_approval must equal not_claimed")
    if policy_contract["publication_clearance"] != "not_claimed":
        raise ProvenanceError("license_policy.publication_clearance must equal not_claimed")
    policy_path = root / policy_relative
    require_regular_file(policy_path, "license policy")
    if sha256_file(policy_path) != policy_sha:
        raise ProvenanceError("license policy bytes differ from the manifest")
    try:
        policy = json.loads(policy_path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise ProvenanceError(f"cannot read license policy: {error}") from error
    validate_license_policy(policy)

    root_module = require_mapping(manifest["root_module"], "root_module")
    require_exact_keys(
        root_module,
        {"path", "version", "source_repository", "declared_license_expression", "license_files"},
        "root_module",
    )
    root_module_path = require_text(root_module["path"], "root_module.path")
    require_text(root_module["version"], "root_module.version")
    root_repository = require_https(
        root_module["source_repository"], "root_module.source_repository"
    )
    if root_repository != source["repository"]:
        raise ProvenanceError("root_module.source_repository must equal source.repository")
    if root_repository != expected_source_repository(root_module_path):
        raise ProvenanceError("root module source repository differs from its module path")
    require_text(
        root_module["declared_license_expression"], "root_module.declared_license_expression"
    )
    if enforce_repository_contract:
        validate_nats_dockerfile(root, source, build, root_module)
    root_license_files = validate_license_files(
        root_module["license_files"], "root_module.license_files"
    )

    raw_modules = require_list(manifest["modules"], "modules")
    if not raw_modules:
        raise ProvenanceError("modules must not be empty")
    modules = [validate_module(value, index) for index, value in enumerate(raw_modules)]
    identities = [(str(module["path"]), str(module["version"])) for module in modules]
    if identities != sorted(set(identities)):
        raise ProvenanceError("modules must be sorted and unique by path/version")

    graph = require_mapping(manifest["graph"], "graph")
    require_exact_keys(
        graph,
        {"resolved_module_count", "downloaded_module_count", "edge_count", "sha256"},
        "graph",
    )
    downloaded_module_count = require_positive_integer(
        graph["downloaded_module_count"], "graph.downloaded_module_count"
    )
    if downloaded_module_count != len(modules) + 1:
        raise ProvenanceError(
            "graph.downloaded_module_count must include the root plus every downloaded module"
        )
    resolved_module_count = require_positive_integer(
        graph["resolved_module_count"], "graph.resolved_module_count"
    )
    if resolved_module_count < downloaded_module_count:
        raise ProvenanceError("graph.resolved_module_count must include every downloaded module")
    require_positive_integer(graph["edge_count"], "graph.edge_count")
    require_sha256(graph["sha256"], "graph.sha256")

    limitations = require_list(manifest["limitations"], "limitations")
    if not limitations or not all(isinstance(item, str) and item.strip() for item in limitations):
        raise ProvenanceError("limitations must contain explicit non-empty statements")

    inventory: list[dict[str, str]] = [
        {
            "ecosystem": "go-source",
            "name": str(root_module["path"]),
            "version": str(root_module["version"]),
            "license": str(root_module["declared_license_expression"]),
        }
    ]
    inventory.extend(
        {
            "ecosystem": "go-source",
            "name": str(module["path"]),
            "version": str(module["version"]),
            "license": str(module["declared_license_expression"]),
        }
        for module in modules
    )
    for owner, version, license_files in [
        (str(root_module["path"]), str(root_module["version"]), root_license_files),
        *[
            (
                str(module["path"]),
                str(module["version"]),
                validate_license_files(
                    module["license_files"], f"module {module['path']} license_files"
                ),
            )
            for module in modules
        ],
    ]:
        inventory.extend(
            {
                "ecosystem": "go-source-license-file",
                "name": f"{owner}/{license_file['path']}",
                "version": version,
                "license": str(license_file["spdx_expression"]),
            }
            for license_file in license_files
        )
    failures = check_dependency_licenses.policy_failures(inventory, policy)
    if failures:
        raise ProvenanceError("license policy rejected source evidence: " + "; ".join(failures))


def parse_json_stream(raw: str, label: str) -> list[dict[str, object]]:
    decoder = json.JSONDecoder()
    position = 0
    values: list[dict[str, object]] = []
    while position < len(raw):
        while position < len(raw) and raw[position].isspace():
            position += 1
        if position == len(raw):
            break
        try:
            value, position = decoder.raw_decode(raw, position)
        except json.JSONDecodeError as error:
            raise ProvenanceError(f"{label} returned malformed JSON: {error}") from error
        values.append(require_mapping(value, f"{label}[{len(values)}]"))
    if not values:
        raise ProvenanceError(f"{label} returned no records")
    return values


def extract_authenticated_source(
    source_archive: Path, destination: Path, source: dict[str, object]
) -> Path:
    require_regular_file(source_archive, "source archive")
    if sha256_file(source_archive) != source["archive_sha256"]:
        raise ProvenanceError("source archive hash differs from the manifest")
    archive_root = str(source["archive_root"])
    root_path = PurePosixPath(archive_root)
    seen: set[str] = set()
    regular_bytes = 0
    try:
        with tarfile.open(source_archive, mode="r:gz") as archive:
            members = archive.getmembers()
            if not members or len(members) > MAX_ARCHIVE_MEMBERS:
                raise ProvenanceError("source archive member count is outside the fixed bound")
            for member in members:
                raw_name = member.name.rstrip("/")
                path = PurePosixPath(raw_name)
                if (
                    not raw_name
                    or path.is_absolute()
                    or any(part in {"", ".", ".."} for part in path.parts)
                ):
                    raise ProvenanceError("source archive contains an unsafe path")
                try:
                    relative = path.relative_to(root_path)
                except ValueError as error:
                    raise ProvenanceError(
                        "source archive contains a member outside its revision root"
                    ) from error
                relative_text = relative.as_posix()
                if relative_text in seen:
                    raise ProvenanceError("source archive contains a duplicate member")
                seen.add(relative_text)
                target = destination.joinpath(*path.parts)
                if relative_text == ".":
                    if not member.isdir():
                        raise ProvenanceError("source archive revision root is not a directory")
                    target.mkdir(parents=True, exist_ok=True)
                    continue
                if member.isdir():
                    target.mkdir(parents=True, exist_ok=True)
                    continue
                if not member.isfile():
                    raise ProvenanceError("source archive contains a link or special member")
                regular_bytes += member.size
                if regular_bytes > MAX_ARCHIVE_REGULAR_BYTES:
                    raise ProvenanceError("source archive regular bytes exceed the fixed bound")
                target.parent.mkdir(parents=True, exist_ok=True)
                source_file = archive.extractfile(member)
                if source_file is None:
                    raise ProvenanceError("source archive regular member cannot be read")
                with source_file, target.open("xb") as output:
                    for chunk in iter(lambda: source_file.read(1024 * 1024), b""):
                        output.write(chunk)
    except (OSError, tarfile.TarError) as error:
        raise ProvenanceError(f"cannot read source archive: {error}") from error
    source_root = destination / archive_root
    if "." not in seen or not source_root.is_dir():
        raise ProvenanceError("source archive has no revision root directory")
    return source_root


def require_local_unix_endpoint(endpoint: str, label: str) -> None:
    parsed = urlparse(endpoint)
    if (
        parsed.scheme != "unix"
        or parsed.netloc
        or not parsed.path.startswith("/")
        or parsed.params
        or parsed.query
        or parsed.fragment
    ):
        raise ProvenanceError(f"{label} must use an absolute local Unix socket")


def validate_local_docker() -> None:
    explicit_host = os.environ.get("DOCKER_HOST", "")
    if explicit_host:
        require_local_unix_endpoint(explicit_host, "DOCKER_HOST")
    try:
        context = subprocess.run(
            ["docker", "context", "show"],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
            timeout=10,
        ).stdout.strip()
        if not context:
            raise ProvenanceError("Docker context name is empty")
        endpoint = subprocess.run(
            [
                "docker",
                "context",
                "inspect",
                context,
                "--format",
                '{{(index .Endpoints "docker").Host}}',
            ],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
            timeout=10,
        ).stdout.strip()
    except (OSError, subprocess.SubprocessError) as error:
        raise ProvenanceError(f"cannot validate the active Docker context: {error}") from error
    require_local_unix_endpoint(endpoint, "active Docker context")


def ensure_builder_image(source: dict[str, object]) -> None:
    builder_image = str(source["builder_image"])
    try:
        inspected = subprocess.run(
            ["docker", "image", "inspect", builder_image],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
            timeout=30,
        )
    except (OSError, subprocess.SubprocessError) as error:
        raise ProvenanceError(f"cannot acquire the digest-pinned Go builder: {error}") from error
    if inspected.returncode == 0:
        return
    try:
        subprocess.run(
            ["docker", "pull", builder_image],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
            timeout=300,
        )
    except (OSError, subprocess.SubprocessError) as error:
        raise ProvenanceError(f"cannot acquire the digest-pinned Go builder: {error}") from error


def run_go(
    arguments: list[str],
    *,
    context: GoReplayContext,
    network: bool = False,
    extra_environment: dict[str, str] | None = None,
) -> str:
    source = context.source
    go_environment = {
        "GOAUTH": "off",
        "GOENV": "off",
        "GOFLAGS": "-mod=readonly",
        "GOINSECURE": "none",
        "GONOPROXY": "none",
        "GONOSUMDB": "none",
        "GOPRIVATE": "none",
        "GOPROXY": str(source["proxy"]),
        "GOSUMDB": str(source["sumdb"]),
        "GOTOOLCHAIN": "local",
        "GOWORK": "off",
    }
    if extra_environment:
        go_environment.update(extra_environment)
    environment = os.environ.copy()
    environment.update(
        {
            **go_environment,
            "GOCACHE": str(context.module_cache / ".build-cache"),
            "GOMODCACHE": str(context.module_cache),
        }
    )
    if context.runner == "local":
        command = ["go", *arguments]
        cwd = context.source_root
    else:
        command = [
            "docker",
            "run",
            "--rm",
            "--pull=never",
            "--network",
            "bridge" if network else "none",
        ]
        if hasattr(os, "getuid") and hasattr(os, "getgid"):
            command.extend(["--user", f"{os.getuid()}:{os.getgid()}"])
        for name, value in sorted(go_environment.items()):
            command.extend(["--env", f"{name}={value}"])
        command.extend(
            [
                "--env",
                "GOCACHE=/tmp/go-build",
                "--env",
                "GOMODCACHE=/gomodcache",
                "--env",
                "HOME=/tmp",
                "--mount",
                f"type=bind,source={context.source_root},target=/source,readonly",
                "--mount",
                f"type=bind,source={context.module_cache},target=/gomodcache",
                "--workdir",
                "/source",
                "--entrypoint",
                "/usr/local/go/bin/go",
                str(source["builder_image"]),
                *arguments,
            ]
        )
        cwd = ROOT
    try:
        completed = subprocess.run(
            command,
            cwd=cwd,
            check=False,
            capture_output=True,
            text=True,
            env=environment,
        )
    except (OSError, subprocess.SubprocessError) as error:
        raise ProvenanceError(f"cannot execute Go {' '.join(arguments)}") from error
    if completed.returncode != 0:
        diagnostic = completed.stderr.strip() or completed.stdout.strip()
        raise ProvenanceError(f"Go {' '.join(arguments)} failed: {diagnostic}")
    return completed.stdout


def run_built_binary(arguments: list[str], *, context: GoReplayContext, host_binary: Path) -> str:
    if context.runner == "local":
        command = [str(host_binary), *arguments]
        cwd = context.source_root
    else:
        container_binary = "/gomodcache/.engram/nats-server"
        command = [
            "docker",
            "run",
            "--rm",
            "--pull=never",
            "--network",
            "none",
        ]
        if hasattr(os, "getuid") and hasattr(os, "getgid"):
            command.extend(["--user", f"{os.getuid()}:{os.getgid()}"])
        command.extend(
            [
                "--mount",
                f"type=bind,source={context.module_cache},target=/gomodcache,readonly",
                "--entrypoint",
                container_binary,
                str(context.source["builder_image"]),
                *arguments,
            ]
        )
        cwd = ROOT
    completed = subprocess.run(
        command,
        cwd=cwd,
        check=False,
        capture_output=True,
        text=True,
        env=os.environ.copy(),
    )
    if completed.returncode != 0:
        diagnostic = completed.stderr.strip() or completed.stdout.strip()
        raise ProvenanceError(f"built binary failed: {diagnostic}")
    return completed.stdout


def cache_path(raw: object, *, context: GoReplayContext, label: str) -> Path:
    text = require_text(raw, label)
    if context.runner == "docker":
        path = PurePosixPath(text)
        try:
            relative = path.relative_to("/gomodcache")
        except ValueError as error:
            raise ProvenanceError(f"{label} escapes the Docker module cache") from error
        candidate = context.module_cache.joinpath(*relative.parts)
    else:
        candidate = Path(text)
    try:
        candidate.resolve().relative_to(context.module_cache.resolve())
    except ValueError as error:
        raise ProvenanceError(f"{label} escapes the module cache") from error
    if not candidate.is_file() and not candidate.is_dir():
        raise ProvenanceError(f"{label} does not exist in the module cache")
    return candidate


def observed_license_files(root: Path) -> list[dict[str, str]]:
    files: list[dict[str, str]] = []
    for path in root.rglob("*"):
        name = path.name.lower()
        if not name.startswith(("license", "licence", "copying", "notice", "copyright")):
            continue
        if path.is_symlink():
            raise ProvenanceError(f"license evidence must not be a symbolic link: {path}")
        if not path.is_file():
            continue
        try:
            relative = path.relative_to(root).as_posix()
        except ValueError as error:
            raise ProvenanceError(f"license evidence escapes source root: {path}") from error
        files.append({"path": relative, "sha256": sha256_file(path)})
    return sorted(files, key=lambda item: item["path"])


def expected_license_files(raw: object, label: str) -> list[dict[str, str]]:
    return [
        {"path": str(item["path"]), "sha256": str(item["sha256"])}
        for item in validate_license_files(raw, label)
    ]


def verify_source(
    manifest: dict[str, object],
    *,
    source_archive: Path,
    runner: str,
) -> None:
    source = require_mapping(manifest["source"], "source")
    if runner == "docker":
        validate_local_docker()
        ensure_builder_image(source)

    with tempfile.TemporaryDirectory(prefix="engram-go-provenance-") as temporary:
        temporary_root = Path(temporary)
        extraction_root = temporary_root / "source"
        extraction_root.mkdir()
        source_root = extract_authenticated_source(source_archive, extraction_root, source)
        source_files = require_mapping(source["files"], "source.files")
        for relative, expected in source_files.items():
            path = source_root / require_relative(relative, f"source.files[{relative!r}]")
            require_regular_file(path, f"source file {relative}")
            if sha256_file(path) != expected:
                raise ProvenanceError(f"source file hash differs: {relative}")

        root_module = require_mapping(manifest["root_module"], "root_module")
        actual_root_licenses = observed_license_files(source_root)
        expected_root_licenses = expected_license_files(
            root_module["license_files"], "root_module.license_files"
        )
        if actual_root_licenses != expected_root_licenses:
            raise ProvenanceError("root license evidence differs from the manifest")

        module_cache = temporary_root / "module-cache"
        module_cache.mkdir()
        context = GoReplayContext(
            runner=runner,
            source_root=source_root,
            module_cache=module_cache,
            source=source,
        )
        version_output = run_go(
            ["version"],
            context=context,
        ).strip()
        expected_version = str(source["go_version"])
        if not version_output.startswith(f"go version {expected_version} "):
            raise ProvenanceError(
                f"Go toolchain differs: expected {expected_version}, got {version_output}"
            )
        download_records = parse_json_stream(
            run_go(
                ["mod", "download", "-json"],
                context=context,
                network=True,
            ),
            "go mod download",
        )
        run_go(
            ["mod", "verify"],
            context=context,
        )
        build = require_mapping(manifest["build"], "build")
        host_binary = module_cache / ".engram/nats-server"
        build_output = "/gomodcache/.engram/nats-server" if runner == "docker" else str(host_binary)
        run_go(
            [
                "build",
                "-buildvcs=false",
                "-trimpath",
                "-ldflags",
                str(build["ldflags"]),
                "-o",
                build_output,
                str(build["package"]),
            ],
            context=context,
            extra_environment={"CGO_ENABLED": "0"},
        )
        require_regular_file(host_binary, "replayed NATS binary")
        observed_version = run_built_binary(
            [str(item) for item in build["version_arguments"]],
            context=context,
            host_binary=host_binary,
        ).strip()
        if observed_version != build["expected_version"]:
            raise ProvenanceError("replayed NATS binary version differs from the manifest")
        build_info = run_go(
            ["version", "-m", build_output],
            context=context,
        ).splitlines()
        if not build_info or not build_info[0].endswith(f": {source['go_version']}"):
            raise ProvenanceError("replayed NATS binary Go version differs from the manifest")
        resolved_with_network = parse_json_stream(
            run_go(
                ["list", "-m", "-json", "all"],
                context=context,
                network=True,
            ),
            "go list resolution",
        )
        list_records = parse_json_stream(
            run_go(
                ["list", "-m", "-json", "all"],
                context=context,
            ),
            "offline go list replay",
        )
        if list_records != resolved_with_network:
            raise ProvenanceError("offline resolved module graph differs after cache priming")
        graph_lines = [
            line.strip()
            for line in run_go(
                ["mod", "graph"],
                context=context,
            ).splitlines()
            if line.strip()
        ]

        for label, records in (("download", download_records), ("list", list_records)):
            for index, record in enumerate(records):
                if record.get("Error") or record.get("Replace"):
                    raise ProvenanceError(f"go {label}[{index}] contains an error or replacement")

        main_records = [record for record in list_records if record.get("Main") is True]
        if len(main_records) != 1 or main_records[0].get("Path") != root_module["path"]:
            raise ProvenanceError("root module differs from the source graph")
        listed_dependencies = {
            (str(record.get("Path", "")), str(record.get("Version", ""))): record
            for record in list_records
            if record.get("Main") is not True
        }
        downloaded_dependencies = {
            (str(record.get("Path", "")), str(record.get("Version", ""))): record
            for record in download_records
        }
        if not set(downloaded_dependencies).issubset(listed_dependencies):
            raise ProvenanceError("a downloaded module is absent from the resolved graph")
        graph = require_mapping(manifest["graph"], "graph")
        if len(list_records) != graph["resolved_module_count"]:
            raise ProvenanceError("resolved module count differs from the manifest")

        observed_modules: list[dict[str, object]] = []
        for identity in sorted(downloaded_dependencies):
            download = downloaded_dependencies[identity]
            listed = listed_dependencies[identity]
            for field in ("Sum", "GoModSum"):
                if download.get(field) != listed.get(field):
                    raise ProvenanceError(f"listed/downloaded {identity} {field} differs")
            module_dir = cache_path(
                download.get("Dir"),
                context=context,
                label=f"{identity} Dir",
            )
            observed_modules.append(
                {
                    "path": identity[0],
                    "version": identity[1],
                    "sum": download.get("Sum"),
                    "go_mod_sum": download.get("GoModSum"),
                    "info_sha256": sha256_file(
                        cache_path(
                            download.get("Info"),
                            context=context,
                            label=f"{identity} Info",
                        )
                    ),
                    "go_mod_sha256": sha256_file(
                        cache_path(
                            download.get("GoMod"),
                            context=context,
                            label=f"{identity} GoMod",
                        )
                    ),
                    "zip_sha256": sha256_file(
                        cache_path(
                            download.get("Zip"),
                            context=context,
                            label=f"{identity} Zip",
                        )
                    ),
                    "license_files": observed_license_files(module_dir),
                }
            )
        expected_modules = [
            {
                "path": module["path"],
                "version": module["version"],
                "sum": module["sum"],
                "go_mod_sum": module["go_mod_sum"],
                "info_sha256": module["info_sha256"],
                "go_mod_sha256": module["go_mod_sha256"],
                "zip_sha256": module["zip_sha256"],
                "license_files": expected_license_files(
                    module["license_files"], f"module {module['path']} license_files"
                ),
            }
            for module in require_list(manifest["modules"], "modules")
            if isinstance(module, dict)
        ]
        if observed_modules != expected_modules:
            raise ProvenanceError("module evidence differs from the exact source graph")

        normalized_graph = "\n".join(sorted(graph_lines)) + "\n"
        if (
            len(graph_lines) != graph["edge_count"]
            or hashlib.sha256(normalized_graph.encode("utf-8")).hexdigest() != graph["sha256"]
        ):
            raise ProvenanceError("module graph differs from the manifest")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--source-archive", type=Path)
    parser.add_argument("--test-local-runner", action="store_true", help=argparse.SUPPRESS)
    arguments = parser.parse_args()
    manifest_path = (
        arguments.manifest if arguments.manifest.is_absolute() else ROOT / arguments.manifest
    )
    try:
        manifest = load_manifest(manifest_path)
        validate_manifest(
            manifest,
            ROOT,
            enforce_repository_contract=not arguments.test_local_runner,
        )
        if (
            arguments.test_local_runner
            and os.environ.get("ENGRAM_GO_PROVENANCE_TEST_LOCAL_RUNNER") != "1"
        ):
            raise ProvenanceError("the local Go runner is test-only and non-authoritative")
        if arguments.test_local_runner and arguments.source_archive is None:
            raise ProvenanceError("the test-only local runner requires --source-archive")
        if arguments.source_archive is not None:
            source_archive = (
                arguments.source_archive
                if arguments.source_archive.is_absolute()
                else Path.cwd() / arguments.source_archive
            )
            verify_source(
                manifest,
                source_archive=source_archive,
                runner="local" if arguments.test_local_runner else "docker",
            )
    except ProvenanceError as error:
        print(f"Go module provenance verification failed: {error}", file=sys.stderr)
        return 1
    modules = require_list(manifest["modules"], "modules")
    if arguments.test_local_runner:
        suffix = " with TEST-ONLY non-authoritative local replay"
    elif arguments.source_archive is not None:
        suffix = " with authoritative source/build replay"
    else:
        suffix = ""
    print(f"Go module provenance manifest passed for {len(modules) + 1} modules{suffix}.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
