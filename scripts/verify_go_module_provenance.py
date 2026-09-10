#!/usr/bin/env python3
"""Fail closed on a checksum-bound Go source/license provenance manifest."""

from __future__ import annotations

import argparse
import base64
from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import selectors
import signal
import time
import uuid
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from urllib.parse import urlparse
from urllib.request import Request, urlopen

import check_dependency_licenses


ROOT = Path(__file__).resolve().parents[1]
SHA256 = re.compile(r"[0-9a-f]{64}")
GIT_COMMIT = re.compile(r"[0-9a-f]{40}")
GO_SUM = re.compile(r"h1:[A-Za-z0-9+/]{43}=")
LICENSE_POLICY_PATH = "config/license-policy.json"
NATS_DOCKERFILE_PATH = "deploy/compose/nats/Dockerfile"
OTEL_DOCKERFILE_PATH = "deploy/compose/otel/Dockerfile"
OTEL_REPOSITORY_INPUTS = {
    OTEL_DOCKERFILE_PATH,
    "deploy/compose/otel/Dockerfile.dockerignore",
    "deploy/compose/otel/builder-config.yaml",
    "deploy/compose/otel/collector.yaml",
    "deploy/compose/otel/collect-module-licenses.sh",
    "versions.lock",
    "LICENSE",
}
OTEL_UPSTREAM_REPOSITORY_CONTRACT = {
    "collector": {
        "repository": "https://github.com/open-telemetry/opentelemetry-collector",
        "revision": "69c0873044e80fe1f0647a0bc5afec6244bcad76",
        "tree": "cc4a7307e91c80494dc1efa1f787eafa8e9078c0",
        "tag_object": "b3663442020694ba79ddaade3c70a50117b1903d",
    },
    "contrib": {
        "repository": "https://github.com/open-telemetry/opentelemetry-collector-contrib",
        "revision": "1120cc0714bf4d14600105e5673c3b00fe87467a",
        "tree": "048889fe99177f7f8aa3cce131d0a44f6cdd4352",
        "tag_object": "c47e1537b827d77dc86120010ec4226d4ce4b798",
    },
}
OTEL_BUILDER_SOURCE_CONTRACT = {
    "builder_source_revision": "f817832365a9a2b829bc7c25feffcf8834585dea",
    "builder_source_tree": "4dc89b1ff09a50c4c4529444f42981d604454909",
    "builder_tag_object": "27fae3a95fdb5e52f2bebb512fbf92e4964f6521",
}
OTEL_UPSTREAM_ASSET_CONTRACT = {
    "collector-LICENSE": {
        "source": "collector",
        "path": "LICENSE",
        "kind": "license",
        "sha256": "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30",
    },
    "contrib-LICENSE": {
        "source": "contrib",
        "path": "LICENSE",
        "kind": "license",
        "sha256": "c71d239df91726fc519c6eb72d318ec65820627232b2f796219e87dcf35d0ab4",
    },
    "contrib-NOTICE": {
        "source": "contrib",
        "path": "NOTICE",
        "kind": "notice",
        "sha256": "6d7a5113049e69b6068c8304f4b2b67be17ae4a4679e1534539481cdcfda3dd9",
    },
}
OTEL_NON_RUNTIME_LEGAL_EVIDENCE = [
    {
        "module_path": "github.com/opencontainers/go-digest",
        "module_version": "v1.0.0",
        "path": "LICENSE.docs",
        "sha256": "a1d1adec3ba691ef6e377a78bbe9e9e2501f2f4a1723d08857da1ac6564e4fed",
        "spdx_expression": "CC-BY-SA-4.0",
        "reason": "documentation-only terms; documentation is not compiled or redistributed",
    },
    {
        "module_path": "github.com/shirou/gopsutil/v4",
        "module_version": "v4.26.7",
        "path": "host/freebsd_headers/utxdb.h",
        "sha256": "2d42dc4bc3fea2b55386ccb2571d218b4d9a911e062a6cdfc27fddf4e5837ca5",
        "spdx_expression": "BSD-2-Clause-FreeBSD",
        "reason": "FreeBSD-only header; the Linux build target neither compiles nor redistributes it",
    },
    {
        "module_path": "gonum.org/v1/gonum",
        "module_version": "v0.17.0",
        "path": "graph/formats/cytoscapejs/testdata/LICENSE",
        "sha256": "440fc58a56a12814e417d2b341da89b050da052dc75bdb235607d37ec5fe74ef",
        "spdx_expression": "MIT",
        "reason": "dependency testdata; the production package closure neither compiles nor redistributes it",
    },
    {
        "module_path": "gonum.org/v1/gonum",
        "module_version": "v0.17.0",
        "path": "graph/formats/rdf/testdata/LICENSE.md",
        "sha256": "76062181303d0412c45193de416dbc8fc0af27d14faf7c4465c95a4a3e3b6d2a",
        "spdx_expression": "LicenseRef-W3C-Test-Suite AND BSD-3-Clause",
        "reason": "dependency testdata; the production package closure neither compiles nor redistributes it",
    },
    {
        "module_path": "gonum.org/v1/gonum",
        "module_version": "v0.17.0",
        "path": "graph/formats/sigmajs/testdata/LICENSE.txt",
        "sha256": "c290307c376305c27040b8086b54ec763e0c3a8b234321a62bb253ab0b494cc0",
        "spdx_expression": "MIT",
        "reason": "dependency testdata; the production package closure neither compiles nor redistributes it",
    },
]
GO_PROXY = "https://proxy.golang.org"
MAX_COMMAND_OUTPUT_BYTES = 256 * 1024 * 1024
COMMAND_TIMEOUT_SECONDS = 30 * 60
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
NON_LEGAL_SOURCE_SUFFIXES = {
    ".go",
    ".html",
    ".js",
    ".json",
    ".jsx",
    ".py",
    ".sh",
    ".tmpl",
    ".ts",
    ".tsx",
    ".yaml",
    ".yml",
}


class ProvenanceError(RuntimeError):
    """The manifest cannot prove its declared source/license contract."""


@dataclass(frozen=True)
class GoReplayContext:
    runner: str
    source_root: Path
    module_cache: Path
    source: dict[str, object]


def open_regular_file_descriptor(path: Path, label: str) -> int:
    """Open one final-component non-symlink regular file without blocking."""
    if not hasattr(os, "O_NOFOLLOW") or not hasattr(os, "O_NONBLOCK"):
        raise ProvenanceError(
            "the host cannot enforce non-symlink, non-blocking provenance file opens"
        )
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    flags |= getattr(os, "O_CLOEXEC", 0)
    file_descriptor: int | None = None
    try:
        file_descriptor = os.open(path, flags)
        if not stat.S_ISREG(os.fstat(file_descriptor).st_mode):
            raise ProvenanceError(f"{label} must be a regular non-symlink file")
        return file_descriptor
    except ProvenanceError:
        if file_descriptor is not None:
            os.close(file_descriptor)
        raise
    except OSError as error:
        if file_descriptor is not None:
            os.close(file_descriptor)
        raise ProvenanceError(f"cannot open or read {label}: {error}") from error


def sha256_file(path: Path) -> str:
    file_descriptor = open_regular_file_descriptor(path, str(path))
    digest = hashlib.sha256()
    try:
        while chunk := os.read(file_descriptor, 1024 * 1024):
            digest.update(chunk)
    except OSError as error:
        raise ProvenanceError(f"cannot read {path}: {error}") from error
    finally:
        os.close(file_descriptor)
    return digest.hexdigest()


def read_regular_file_bytes(path: Path, label: str) -> bytes:
    """Read one non-symlink regular file through a single bound descriptor."""
    file_descriptor = open_regular_file_descriptor(path, label)
    try:
        payload = bytearray()
        while chunk := os.read(file_descriptor, 1024 * 1024):
            payload.extend(chunk)
        return bytes(payload)
    except OSError as error:
        raise ProvenanceError(f"cannot read {label}: {error}") from error
    finally:
        os.close(file_descriptor)


def read_authenticated_file_bytes(path: Path, label: str, expected_sha256: str) -> bytes:
    """Read and authenticate one path through the same bound descriptor."""
    payload = read_regular_file_bytes(path, label)
    if hashlib.sha256(payload).hexdigest() != expected_sha256:
        raise ProvenanceError(f"{label} hash differs")
    return payload


def run_bounded_process(
    command: list[str],
    *,
    cwd: Path,
    environment: dict[str, str],
    label: str,
    timeout_seconds: float = COMMAND_TIMEOUT_SECONDS,
    max_output_bytes: int = MAX_COMMAND_OUTPUT_BYTES,
) -> subprocess.CompletedProcess[str]:
    """Run one process with a deadline and a combined stdout/stderr byte cap."""
    if timeout_seconds <= 0 or max_output_bytes <= 0:
        raise ProvenanceError(f"{label} process bounds must be positive")
    container_name = None
    if command[:2] == ["docker", "run"]:
        container_name = "engram-provenance-" + uuid.uuid4().hex
        command = [*command[:2], "--name", container_name, *command[2:]]
    try:
        process = subprocess.Popen(
            command,
            cwd=cwd,
            env=environment,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=False,
            start_new_session=True,
        )
    except (OSError, subprocess.SubprocessError) as error:
        raise ProvenanceError(f"cannot execute {label}: {error}") from error
    if process.stdout is None or process.stderr is None:
        process.kill()
        process.wait()
        raise ProvenanceError(f"cannot capture {label} output")

    selector = selectors.DefaultSelector()
    selector.register(process.stdout, selectors.EVENT_READ, "stdout")
    selector.register(process.stderr, selectors.EVENT_READ, "stderr")
    output = {"stdout": bytearray(), "stderr": bytearray()}
    output_bytes = 0
    deadline = time.monotonic() + timeout_seconds

    def terminate() -> None:
        try:
            os.killpg(process.pid, signal.SIGKILL)
        except (OSError, ProcessLookupError):
            try:
                process.kill()
            except OSError:
                pass
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            pass

    try:
        while selector.get_map():
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise ProvenanceError(f"{label} timed out after {timeout_seconds:g} seconds")
            events = selector.select(min(remaining, 0.25))
            for key, _ in events:
                try:
                    chunk = os.read(key.fd, 64 * 1024)
                except OSError as error:
                    raise ProvenanceError(f"cannot read {label} output: {error}") from error
                if not chunk:
                    selector.unregister(key.fileobj)
                    key.fileobj.close()
                    continue
                output_bytes += len(chunk)
                if output_bytes > max_output_bytes:
                    raise ProvenanceError(f"{label} output exceeds {max_output_bytes} bytes")
                output[str(key.data)].extend(chunk)
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise ProvenanceError(f"{label} timed out after {timeout_seconds:g} seconds")
        try:
            returncode = process.wait(timeout=remaining)
        except subprocess.TimeoutExpired as error:
            raise ProvenanceError(f"{label} timed out after {timeout_seconds:g} seconds") from error
        try:
            stdout = bytes(output["stdout"]).decode("utf-8")
            stderr = bytes(output["stderr"]).decode("utf-8")
        except UnicodeError as error:
            raise ProvenanceError(f"{label} returned non-UTF-8 output") from error
        if container_name is not None and returncode != 0:
            raise ProvenanceError(f"{label} failed ({returncode}): {stderr.strip()}")
    except BaseException as error:
        terminate()
        if container_name is not None:
            # Docker owns the worker separately from its CLI process group.
            cleanup = run_bounded_process(
                ["docker", "rm", "--force", container_name],
                cwd=cwd,
                environment=environment,
                label="owned provenance container cleanup",
                timeout_seconds=10,
                max_output_bytes=4096,
            )
            if cleanup.returncode != 0:
                raise ProvenanceError(
                    f"{label}: {error}; owned container cleanup failed"
                ) from error
        raise
    finally:
        selector.close()
        for stream in (process.stdout, process.stderr):
            if not stream.closed:
                stream.close()

    return subprocess.CompletedProcess(command, returncode, stdout, stderr)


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


def _unique_json_object(pairs: list[tuple[str, object]]) -> dict[str, object]:
    value: dict[str, object] = {}
    for key, item in pairs:
        if key in value:
            raise ValueError(f"duplicate JSON member {key!r}")
        value[key] = item
    return value


def go_info_semantic_sha256_bytes(payload: bytes, label: str, expected_version: str) -> str:
    """Hash the complete Go revision-info object independent of JSON member order."""
    try:
        value = json.loads(
            payload.decode("utf-8"),
            object_pairs_hook=_unique_json_object,
        )
    except (UnicodeError, json.JSONDecodeError, ValueError) as error:
        raise ProvenanceError(f"cannot read {label}: {error}") from error
    info = require_mapping(value, label)
    required_keys = {"Version", "Time"}
    allowed_keys = {*required_keys, "Origin"}
    if not required_keys.issubset(info) or not set(info).issubset(allowed_keys):
        raise ProvenanceError(f"{label} must contain Version and Time with optional Origin only")
    if require_text(info["Version"], f"{label}.Version") != expected_version:
        raise ProvenanceError(f"{label}.Version differs from the module identity")
    require_text(info["Time"], f"{label}.Time")
    if "Origin" in info:
        origin = require_mapping(info["Origin"], f"{label}.Origin")
        required_origin_keys = {"VCS", "URL", "Hash"}
        allowed_origin_keys = {
            *required_origin_keys,
            "Subdir",
            "TagPrefix",
            "TagSum",
            "Ref",
            "RepoSum",
        }
        if not required_origin_keys.issubset(origin) or not set(origin).issubset(
            allowed_origin_keys
        ):
            raise ProvenanceError(
                f"{label}.Origin has an incomplete or unsupported Go revision identity"
            )
        if require_text(origin["VCS"], f"{label}.Origin.VCS") != "git":
            raise ProvenanceError(f"{label}.Origin.VCS must equal git")
        require_https(origin["URL"], f"{label}.Origin.URL")
        if GIT_COMMIT.fullmatch(require_text(origin["Hash"], f"{label}.Origin.Hash")) is None:
            raise ProvenanceError(f"{label}.Origin.Hash must be a lowercase Git commit")
        for optional_key in ("Subdir", "TagPrefix", "TagSum", "Ref", "RepoSum"):
            if optional_key in origin:
                require_text(origin[optional_key], f"{label}.Origin.{optional_key}")
    canonical = json.dumps(
        info,
        ensure_ascii=False,
        separators=(",", ":"),
        sort_keys=True,
    ).encode("utf-8")
    return hashlib.sha256(canonical).hexdigest()


def go_info_semantic_sha256(path: Path, label: str, expected_version: str) -> str:
    return go_info_semantic_sha256_bytes(
        read_regular_file_bytes(path, label),
        label,
        expected_version,
    )


def go_mod_h1_bytes(payload: bytes) -> str:
    """Recompute Go's dirhash.Hash1 checksum for one go.mod payload."""
    file_sha256 = hashlib.sha256(payload).hexdigest()
    summary = f"{file_sha256}  go.mod\n".encode("utf-8")
    return "h1:" + base64.b64encode(hashlib.sha256(summary).digest()).decode("ascii")


def go_mod_h1(path: Path, label: str) -> str:
    """Recompute Go's dirhash.Hash1 checksum for one go.mod file."""
    return go_mod_h1_bytes(read_regular_file_bytes(path, label))


def resolved_only_go_mod_sum_bytes(payload: bytes, label: str, recorded: str | None) -> str:
    computed = go_mod_h1_bytes(payload)
    if recorded is not None:
        if GO_SUM.fullmatch(recorded) is None or recorded != computed:
            raise ProvenanceError(f"{label} generated go.sum evidence differs")
    return computed


def resolved_only_go_mod_sum(path: Path, label: str, recorded: str | None) -> str:
    return resolved_only_go_mod_sum_bytes(
        read_regular_file_bytes(path, f"{label} go.mod"),
        label,
        recorded,
    )


def validate_nats_manifest(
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


def validate_otel_module(value: object, index: int) -> dict[str, object]:
    label = f"modules[{index}]"
    module = require_mapping(value, label)
    require_exact_keys(
        module,
        {
            "path",
            "version",
            "sum",
            "go_mod_sum",
            "info_semantic_sha256",
            "go_mod_sha256",
            "zip_sha256",
            "declared_license_expression",
            "legal_files",
        },
        label,
    )
    require_text(module["path"], f"{label}.path")
    require_text(module["version"], f"{label}.version")
    for field in ("sum", "go_mod_sum"):
        checksum = require_text(module[field], f"{label}.{field}")
        if GO_SUM.fullmatch(checksum) is None:
            raise ProvenanceError(f"{label}.{field} must be a Go h1 checksum")
    for field in ("info_semantic_sha256", "go_mod_sha256", "zip_sha256"):
        require_sha256(module[field], f"{label}.{field}")
    require_text(
        module["declared_license_expression"],
        f"{label}.declared_license_expression",
    )
    validate_otel_legal_files(module["legal_files"], f"{label}.legal_files")
    return module


def otel_legal_kind(relative: str) -> str:
    name = PurePosixPath(relative).name.lower()
    if name.startswith(("license", "licence", "licensing", "copying")):
        return "license"
    if name.startswith("notice"):
        return "notice"
    if name.startswith("patents"):
        return "patent"
    if name.startswith("copyright"):
        return "copyright"
    raise ProvenanceError(f"OTel legal evidence has an unsupported name: {relative}")


def validate_otel_legal_files(value: object, label: str) -> list[dict[str, object]]:
    raw_files = require_list(value, label)
    if not raw_files:
        raise ProvenanceError(f"{label} must retain at least one legal file")
    files: list[dict[str, object]] = []
    for index, raw_file in enumerate(raw_files):
        item_label = f"{label}[{index}]"
        legal_file = require_mapping(raw_file, item_label)
        require_exact_keys(
            legal_file,
            {"path", "sha256", "kind", "spdx_expression"},
            item_label,
        )
        relative = require_relative(legal_file["path"], f"{item_label}.path")
        if legal_file["kind"] != otel_legal_kind(relative):
            raise ProvenanceError(f"{item_label}.kind differs from its legal-evidence name")
        require_sha256(legal_file["sha256"], f"{item_label}.sha256")
        if legal_file["kind"] == "license":
            require_text(legal_file["spdx_expression"], f"{item_label}.spdx_expression")
        elif legal_file["spdx_expression"] is not None:
            raise ProvenanceError(
                f"{item_label}.spdx_expression must be null for attribution evidence"
            )
        files.append(legal_file)
    paths = [str(item["path"]) for item in files]
    if paths != sorted(set(paths)):
        raise ProvenanceError(f"{label} paths must be sorted and unique")
    if not any(item["kind"] == "license" for item in files):
        raise ProvenanceError(f"{label} must retain primary license evidence")
    return files


def validate_otel_resolved_only_module(value: object, index: int) -> dict[str, object]:
    label = f"resolved_only_modules[{index}]"
    module = require_mapping(value, label)
    require_exact_keys(
        module,
        {
            "path",
            "version",
            "go_mod_sum",
            "info_semantic_sha256",
            "go_mod_sha256",
        },
        label,
    )
    require_text(module["path"], f"{label}.path")
    require_text(module["version"], f"{label}.version")
    if GO_SUM.fullmatch(require_text(module["go_mod_sum"], f"{label}.go_mod_sum")) is None:
        raise ProvenanceError(f"{label}.go_mod_sum must be a Go h1 checksum")
    require_sha256(module["info_semantic_sha256"], f"{label}.info_semantic_sha256")
    require_sha256(module["go_mod_sha256"], f"{label}.go_mod_sha256")
    return module


def validate_otel_dockerfile(
    dockerfile_payload: bytes,
    module_license_collector_sha256: str,
    source: dict[str, object],
    build: dict[str, object],
    generated: dict[str, object],
    compiled: dict[str, object],
    modules: list[dict[str, object]],
    non_legal_name_collisions: list[dict[str, str]],
    graph: dict[str, object],
) -> None:
    try:
        dockerfile = dockerfile_payload.decode("utf-8")
    except UnicodeError as error:
        raise ProvenanceError(f"cannot read OTel Dockerfile: {error}") from error
    generated_files = require_mapping(generated["files"], "generated.files")
    upstream_assets = [
        require_mapping(item, f"source.upstream_assets[{index}]")
        for index, item in enumerate(
            require_list(source["upstream_assets"], "source.upstream_assets")
        )
    ]
    asset_variables = {
        "collector-LICENSE": "collector_headers",
        "contrib-LICENSE": "contrib_license_headers",
        "contrib-NOTICE": "contrib_notice_headers",
    }
    normalized_source_modules = (
        "\n".join(sorted(f"{module['path']}@{module['version']}" for module in modules)) + "\n"
    )
    source_module_list_sha256 = hashlib.sha256(
        normalized_source_modules.encode("utf-8")
    ).hexdigest()
    legal_bundle_lines = sorted(
        f"{legal_file['sha256']}  {module['path']}@{module['version']}/{legal_file['path']}"
        for module in modules
        for legal_file in validate_otel_legal_files(
            module["legal_files"], f"module {module['path']} legal_files"
        )
    )
    legal_bundle_sha256 = hashlib.sha256(
        ("\n".join(legal_bundle_lines) + "\n").encode("utf-8")
    ).hexdigest()
    collision_lines = sorted(
        f"{collision['sha256']}  {collision['module_path']}@"
        f"{collision['module_version']}/{collision['path']}"
        for collision in non_legal_name_collisions
    )
    collision_sha256 = hashlib.sha256(
        ("\n".join(collision_lines) + "\n").encode("utf-8")
    ).hexdigest()
    offline_go = (
        "GOPROXY=file:///go/pkg/mod/cache/download GOSUMDB=off "
        "GOFLAGS=-mod=readonly GOTOOLCHAIN=local"
    )
    target_fragments: list[str] = []
    for arch in build["target_arches"]:
        target_name = f"{build['target_os']}/{arch}"
        target = require_mapping(compiled[target_name], f"compiled[{target_name!r}]")
        target_fragments.append(
            f"{arch}) expected_package_count={target['package_count']}; "
            f"expected_package_sha256={target['package_list_sha256']}; "
            f"expected_compiled_module_count={target['module_count']}; "
            f"expected_compiled_module_sha256={target['module_list_sha256']} ;;"
        )
    fragments = [
        f"FROM {source['ocb_image']} AS ocb",
        f"FROM {source['go_builder_image']} AS build",
        "ENV GOAUTH=off \\",
        "    GOENV=off \\",
        "    GOINSECURE=none \\",
        "    GONOPROXY=none \\",
        "    GONOSUMDB=none \\",
        "    GOPRIVATE=none \\",
        "    GOWORK=off \\",
        "    HOME=/tmp",
        "COPY --chmod=0555 collect-module-licenses.sh /src/collect-module-licenses.sh",
        f"echo '{module_license_collector_sha256}  "
        "/src/collect-module-licenses.sh' | sha256sum -c -;",
        f"/usr/local/bin/{build['generator']} --skip-compilation --config /src/builder-config.yaml;",
        f"GOTOOLCHAIN=local go mod edit -require=golang.org/x/mod@v{build['x_mod_version']};",
        "GOTOOLCHAIN=local go mod tidy;",
        "GOTOOLCHAIN=local go mod download;",
        f"GOTOOLCHAIN=local go list -deps -tags {build['build_tags'][0]} {build['package']} >/dev/null;",
        "GOTOOLCHAIN=local go list -m all >/dev/null;",
        "GOTOOLCHAIN=local go mod graph >/dev/null",
        "RUN --network=none set -eux;",
        "export CGO_ENABLED=0;",
        f"test \"$(GOTOOLCHAIN=local go env GOOS)\" = '{build['target_os']}';",
        'target_arch="$(GOTOOLCHAIN=local go env GOARCH)";',
        *target_fragments,
        '*) echo "unsupported OTel target architecture: $target_arch" >&2; exit 1 ;;',
        f"{offline_go} go list -m -f "
        "'{{if and (not .Main) .Dir}}{{.Path}}@{{.Version}}{{end}}' all | "
        "sed '/^$/d' | LC_ALL=C sort > /tmp/otel-source-modules;",
        f'test "$(wc -l < /tmp/otel-source-modules)" -eq {len(modules)};',
        f"echo '{source_module_list_sha256}  /tmp/otel-source-modules' | sha256sum -c -;",
        f"{offline_go} go list -deps -tags {build['build_tags'][0]} "
        f"{build['package']} | LC_ALL=C sort > /tmp/otel-compiled-packages;",
        'test "$(wc -l < /tmp/otel-compiled-packages)" -eq "$expected_package_count";',
        'echo "$expected_package_sha256  /tmp/otel-compiled-packages" | sha256sum -c -;',
        f"{offline_go} go list -deps -tags {build['build_tags'][0]} -f "
        "'{{with .Module}}{{if not .Main}}{{.Path}}@{{.Version}}{{end}}{{end}}' "
        f"{build['package']} | sed '/^$/d' | LC_ALL=C sort -u > "
        "/tmp/otel-compiled-modules;",
        'test "$(wc -l < /tmp/otel-compiled-modules)" -eq "$expected_compiled_module_count";',
        'echo "$expected_compiled_module_sha256  /tmp/otel-compiled-modules" | sha256sum -c -;',
        f"{offline_go} go list -m all > /tmp/otel-resolved-modules;",
        f'test "$(wc -l < /tmp/otel-resolved-modules)" -eq {graph["resolved_module_count"]};',
        f"echo '{graph['module_list_sha256']}  /tmp/otel-resolved-modules' | sha256sum -c -;",
        f"{offline_go} go mod graph | LC_ALL=C sort > /tmp/otel-module-graph;",
        f'test "$(wc -l < /tmp/otel-module-graph)" -eq {graph["edge_count"]};',
        f"echo '{graph['sha256']}  /tmp/otel-module-graph' | sha256sum -c -;",
        "GOTOOLCHAIN=local go mod verify;",
        f"{offline_go} "
        f"/src/collect-module-licenses.sh /out/licenses/go-modules {len(modules)} "
        f"{source_module_list_sha256} {len(legal_bundle_lines)} {legal_bundle_sha256} "
        f"{len(collision_lines)} {collision_sha256};",
        *[
            f"echo '{generated_files[relative]}  {relative}' | sha256sum -c -;"
            for relative in sorted(generated_files)
        ],
        "CGO_ENABLED=0 GOMAXPROCS=1 GOPROXY=file:///go/pkg/mod/cache/download "
        "GOSUMDB=off GOFLAGS=-mod=readonly "
        "GOTOOLCHAIN=local go build -p=1 -buildvcs=false -trimpath",
        f"-tags {build['build_tags'][0]} -ldflags '{build['ldflags']}' -o /out/{build['output']} {build['package']};",
        f"test \"$({offline_go} go list -m -f '{{{{.Version}}}}' golang.org/x/mod)\" = 'v{build['x_mod_version']}';",
        f"go version -m /out/{build['output']} | grep -F '{source['go_version']}';",
        f'go version -m /out/{build["output"]} | awk \'$1 == "build" && $2 == "GOOS={build["target_os"]}" {{ found = 1 }} END {{ exit !found }}\';',
        f'go version -m /out/{build["output"]} | awk -v target_arch="$target_arch" \'$1 == "build" && $2 == "GOARCH=" target_arch {{ found = 1 }} END {{ exit !found }}\';',
        f"test \"$(/out/{build['output']} --version)\" = '{build['expected_version']}'",
        "COPY --from=build /out/licenses /usr/share/licenses/opentelemetry-collector",
        *[
            f'{asset_variables[str(asset["name"])]}="$(wget --max-redirect=0 -S -O '
            f"/out/licenses/{asset['name']} '{asset['url']}' 2>&1)\";"
            for asset in upstream_assets
        ],
        *[
            "test \"$(printf '%s\\n' \""
            f"${asset_variables[str(asset['name'])]}\" | grep -c '^  HTTP/')\" -eq 1;"
            for asset in upstream_assets
        ],
        *[
            "printf '%s\\n' \"$"
            f"{asset_variables[str(asset['name'])]}\" | grep -Eq '^  HTTP/1\\.[01] 200 ';"
            for asset in upstream_assets
        ],
        *[
            f"echo '{asset['sha256']}  /out/licenses/{asset['name']}' | sha256sum -c -;"
            for asset in upstream_assets
        ],
    ]
    missing = [fragment for fragment in fragments if dockerfile.count(fragment) != 1]
    if missing or "go mod download all" in dockerfile:
        raise ProvenanceError("OTel Dockerfile differs from the generated build contract")


def load_otel_lock(payload: bytes) -> dict[str, object]:
    try:
        value = tomllib.loads(payload.decode("utf-8"))
    except (UnicodeError, tomllib.TOMLDecodeError) as error:
        raise ProvenanceError(f"cannot read versions.lock: {error}") from error
    root_value = require_mapping(value, "versions.lock")
    return require_mapping(root_value.get("otel"), "versions.lock[otel]")


def validate_otel_manifest(manifest: dict[str, object], root: Path) -> None:
    require_exact_keys(
        manifest,
        {
            "schema_version",
            "task_id",
            "profile",
            "artifact",
            "ecosystem",
            "scope",
            "source",
            "build",
            "repository_inputs",
            "license_policy",
            "root_module",
            "generated",
            "compiled",
            "graph",
            "modules",
            "resolved_only_modules",
            "non_runtime_legal_evidence",
            "non_legal_name_collisions",
            "limitations",
        },
        "manifest",
    )
    if type(manifest["schema_version"]) is not int or manifest["schema_version"] != 4:
        raise ProvenanceError("OTel manifest.schema_version must equal integer 4")
    if (
        manifest["task_id"] != "M0-011"
        or manifest["ecosystem"] != "go"
        or manifest["profile"] != "otel-generated"
    ):
        raise ProvenanceError("manifest must be the M0-011 generated OTel Go contract")
    require_text(manifest["artifact"], "manifest.artifact")
    require_text(manifest["scope"], "manifest.scope")

    inputs = require_mapping(manifest["repository_inputs"], "repository_inputs")
    if set(inputs) != OTEL_REPOSITORY_INPUTS:
        raise ProvenanceError("repository_inputs differ from the canonical OTel build inputs")
    input_payloads: dict[str, bytes] = {}
    for relative, digest in sorted(inputs.items()):
        safe_relative = require_relative(relative, f"repository_inputs[{relative!r}]")
        expected = require_sha256(digest, f"repository_inputs[{relative!r}]")
        payload = read_regular_file_bytes(
            root / safe_relative,
            f"repository input {safe_relative}",
        )
        if hashlib.sha256(payload).hexdigest() != expected:
            raise ProvenanceError(f"repository input hash differs: {safe_relative}")
        input_payloads[safe_relative] = payload

    source = require_mapping(manifest["source"], "source")
    require_exact_keys(
        source,
        {
            "repository",
            "ocb_image",
            "go_builder_image",
            "go_version",
            "proxy",
            "sumdb",
            "upstream_assets",
        },
        "source",
    )
    require_https(source["repository"], "source.repository")
    for field in ("ocb_image", "go_builder_image"):
        image = require_text(source[field], f"source.{field}")
        if image.count("@sha256:") != 1:
            raise ProvenanceError(f"source.{field} must be digest pinned")
        require_sha256(image.rsplit("@sha256:", 1)[1], f"source.{field} digest")
    go_version = require_text(source["go_version"], "source.go_version")
    if re.fullmatch(r"go1\.\d+\.\d+", go_version) is None:
        raise ProvenanceError("source.go_version must be an exact Go patch version")
    if source["proxy"] != GO_PROXY or source["sumdb"] != "sum.golang.org":
        raise ProvenanceError("OTel source must use only the authenticated public Go proxy")
    upstream_assets = require_list(source["upstream_assets"], "source.upstream_assets")
    if len(upstream_assets) != 3:
        raise ProvenanceError("source.upstream_assets must bind the three redistributed OTel files")
    lock = load_otel_lock(input_payloads["versions.lock"])
    if lock.get("release_tag") != "v0.159.0":
        raise ProvenanceError("versions.lock[otel].release_tag differs from reviewed authority")
    for lock_key, expected_value in OTEL_BUILDER_SOURCE_CONTRACT.items():
        if lock.get(lock_key) != expected_value:
            raise ProvenanceError(f"versions.lock[otel].{lock_key} differs from reviewed authority")
    for source_name, expected_source in OTEL_UPSTREAM_REPOSITORY_CONTRACT.items():
        for lock_suffix, contract_key in (
            ("source_revision", "revision"),
            ("source_tree", "tree"),
            ("tag_object", "tag_object"),
        ):
            lock_key = f"{source_name}_{lock_suffix}"
            if lock.get(lock_key) != expected_source[contract_key]:
                raise ProvenanceError(
                    f"versions.lock[otel].{lock_key} differs from reviewed authority"
                )
    observed_asset_names: list[str] = []
    for index, raw_asset in enumerate(upstream_assets):
        label = f"source.upstream_assets[{index}]"
        asset = require_mapping(raw_asset, label)
        require_exact_keys(
            asset,
            {
                "name",
                "repository",
                "revision",
                "path",
                "url",
                "sha256",
                "kind",
                "spdx_expression",
            },
            label,
        )
        name = require_text(asset["name"], f"{label}.name")
        observed_asset_names.append(name)
        expected_asset = OTEL_UPSTREAM_ASSET_CONTRACT.get(name)
        if expected_asset is None:
            raise ProvenanceError(f"{label}.name is not a canonical OTel legal asset")
        expected_source = OTEL_UPSTREAM_REPOSITORY_CONTRACT[str(expected_asset["source"])]
        repository = require_https(asset["repository"], f"{label}.repository")
        revision = require_text(asset["revision"], f"{label}.revision")
        if GIT_COMMIT.fullmatch(revision) is None:
            raise ProvenanceError(f"{label}.revision must be a full lowercase Git commit")
        relative = require_relative(asset["path"], f"{label}.path")
        url = require_https(asset["url"], f"{label}.url")
        expected_prefix = repository.replace(
            "https://github.com/", "https://raw.githubusercontent.com/"
        )
        if url != f"{expected_prefix}/{revision}/{relative}":
            raise ProvenanceError(f"{label}.url must bind repository, revision, and path")
        require_sha256(asset["sha256"], f"{label}.sha256")
        if asset["kind"] not in {"license", "notice"}:
            raise ProvenanceError(f"{label}.kind must be license or notice")
        if (
            repository != expected_source["repository"]
            or relative != expected_asset["path"]
            or asset["kind"] != expected_asset["kind"]
            or revision != expected_source["revision"]
            or asset["sha256"] != expected_asset["sha256"]
        ):
            raise ProvenanceError(f"{label} differs from reviewed upstream authority")
        if asset["kind"] == "license":
            if require_text(asset["spdx_expression"], f"{label}.spdx_expression") != "Apache-2.0":
                raise ProvenanceError(f"{label}.spdx_expression must equal Apache-2.0")
        elif asset["spdx_expression"] is not None:
            raise ProvenanceError(f"{label}.spdx_expression must be null for notice evidence")
    if observed_asset_names != list(OTEL_UPSTREAM_ASSET_CONTRACT):
        raise ProvenanceError("source.upstream_assets must use canonical order and identities")

    build = require_mapping(manifest["build"], "build")
    require_exact_keys(
        build,
        {
            "generator",
            "generated_root",
            "module",
            "target_os",
            "target_arches",
            "offline_module_proxy",
            "version",
            "package",
            "output",
            "cgo_enabled",
            "build_tags",
            "ldflags",
            "max_procs",
            "x_mod_version",
            "version_arguments",
            "expected_version",
        },
        "build",
    )
    if build["generator"] != "ocb" or build["generated_root"] != "_build":
        raise ProvenanceError("build must use OCB and its canonical generated root")
    module_path = require_text(build["module"], "build.module")
    version = require_text(build["version"], "build.version")
    if build["package"] != "." or build["output"] != "otelcol-contrib":
        raise ProvenanceError("build must target the generated root collector package")
    if build["target_os"] != "linux":
        raise ProvenanceError("build.target_os must equal linux")
    if build["target_arches"] != ["amd64", "arm64"]:
        raise ProvenanceError("build.target_arches must equal ['amd64', 'arm64']")
    if build["cgo_enabled"] is not False or build["build_tags"] != ["grpcnotrace"]:
        raise ProvenanceError("build must preserve the static grpcnotrace contract")
    if (
        build["ldflags"] != "-s -w"
        or build["x_mod_version"] != "0.40.0"
        or build["max_procs"] != 1
        or build["offline_module_proxy"] != "file:///go/pkg/mod/cache/download"
    ):
        raise ProvenanceError("build flags or x/mod security floor differ")
    if build["version_arguments"] != ["--version"]:
        raise ProvenanceError("build.version_arguments must equal ['--version']")
    if build["expected_version"] != f"otelcol-contrib version {version}":
        raise ProvenanceError("build version output differs from the generated identity")
    build_lock_fields = {
        "version": version,
        "builder_version": version,
        "go_version": go_version.removeprefix("go"),
        "x_mod_version": build["x_mod_version"],
        "build_max_procs": build["max_procs"],
        "offline_module_proxy": build["offline_module_proxy"],
    }
    for lock_key, expected_value in build_lock_fields.items():
        if lock.get(lock_key) != expected_value:
            raise ProvenanceError(f"versions.lock[otel].{lock_key} differs from the manifest")

    if (
        lock.get("module_license_collector_sha256")
        != inputs["deploy/compose/otel/collect-module-licenses.sh"]
    ):
        raise ProvenanceError(
            "versions.lock[otel].module_license_collector_sha256 differs from the manifest"
        )
    repository_lock_fields = {
        "builder_manifest_sha256": inputs["deploy/compose/otel/builder-config.yaml"],
        "engram_config_sha256": inputs["deploy/compose/otel/collector.yaml"],
        "module_download_mode": "noarg-plus-grpcnotrace-closure",
    }
    for lock_key, expected_value in repository_lock_fields.items():
        if lock.get(lock_key) != expected_value:
            raise ProvenanceError(f"versions.lock[otel].{lock_key} differs from the manifest")

    policy_contract = require_mapping(manifest["license_policy"], "license_policy")
    require_exact_keys(
        policy_contract,
        {"path", "sha256", "evaluation", "legal_approval", "publication_clearance"},
        "license_policy",
    )
    policy_relative = require_relative(policy_contract["path"], "license_policy.path")
    if policy_relative != LICENSE_POLICY_PATH:
        raise ProvenanceError("license_policy.path must name the canonical repository policy")
    if (
        policy_contract["evaluation"] != "pass"
        or policy_contract["legal_approval"] != "not_claimed"
        or policy_contract["publication_clearance"] != "not_claimed"
    ):
        raise ProvenanceError("license policy decisions must pass without claiming human approval")
    policy_payload = read_authenticated_file_bytes(
        root / policy_relative,
        "license policy",
        require_sha256(policy_contract["sha256"], "license_policy.sha256"),
    )
    try:
        policy = validate_license_policy(json.loads(policy_payload.decode("utf-8")))
    except (UnicodeError, json.JSONDecodeError) as error:
        raise ProvenanceError(f"cannot read license policy: {error}") from error

    root_module = require_mapping(manifest["root_module"], "root_module")
    require_exact_keys(
        root_module,
        {"path", "version", "source_repository", "declared_license_expression", "license_files"},
        "root_module",
    )
    if root_module["path"] != module_path or root_module["version"] != version:
        raise ProvenanceError("root_module must equal the generated build identity")
    if root_module["source_repository"] != source["repository"]:
        raise ProvenanceError("root_module.source_repository must equal source.repository")
    if expected_source_repository(module_path) != source["repository"]:
        raise ProvenanceError("root module source mapping differs")
    require_text(
        root_module["declared_license_expression"], "root_module.declared_license_expression"
    )
    root_license_files = validate_license_files(
        root_module["license_files"], "root_module.license_files"
    )
    if root_license_files != [
        {
            "path": "LICENSE",
            "sha256": hashlib.sha256(input_payloads["LICENSE"]).hexdigest(),
            "spdx_expression": "Apache-2.0",
        }
    ]:
        raise ProvenanceError("root module license evidence differs from repository LICENSE")

    generated = require_mapping(manifest["generated"], "generated")
    require_exact_keys(generated, {"module", "version", "files"}, "generated")
    if generated["module"] != module_path or generated["version"] != version:
        raise ProvenanceError("generated identity differs from the build identity")
    generated_files = require_mapping(generated["files"], "generated.files")
    expected_generated_files = {
        "components.go",
        "go.mod",
        "go.sum",
        "main.go",
        "main_others.go",
        "main_windows.go",
    }
    if set(generated_files) != expected_generated_files:
        raise ProvenanceError("generated.files must bind the complete OCB output")
    for relative, digest in generated_files.items():
        require_relative(relative, f"generated.files[{relative!r}]")
        require_sha256(digest, f"generated.files[{relative!r}]")
    generated_lock_keys = {
        "components.go": "generated_components_go_sha256",
        "go.mod": "generated_go_mod_sha256",
        "go.sum": "generated_go_sum_sha256",
        "main.go": "generated_main_go_sha256",
        "main_others.go": "generated_main_others_go_sha256",
        "main_windows.go": "generated_main_windows_go_sha256",
    }
    for relative, lock_key in generated_lock_keys.items():
        if lock.get(lock_key) != generated_files[relative]:
            raise ProvenanceError(f"versions.lock[otel].{lock_key} differs from the manifest")

    raw_modules = require_list(manifest["modules"], "modules")
    if not raw_modules:
        raise ProvenanceError("modules must not be empty")
    modules = [validate_otel_module(value, index) for index, value in enumerate(raw_modules)]
    identities = [(str(item["path"]), str(item["version"])) for item in modules]
    if identities != sorted(set(identities)):
        raise ProvenanceError("modules must be sorted and unique by path/version")

    resolved_only_modules = [
        validate_otel_resolved_only_module(value, index)
        for index, value in enumerate(
            require_list(manifest["resolved_only_modules"], "resolved_only_modules")
        )
    ]
    resolved_only_identities = [
        (str(item["path"]), str(item["version"])) for item in resolved_only_modules
    ]
    if resolved_only_identities != sorted(set(resolved_only_identities)):
        raise ProvenanceError("resolved_only_modules must be sorted and unique by path/version")
    if set(identities).intersection(resolved_only_identities):
        raise ProvenanceError("source and resolved-only module identities must be disjoint")

    non_runtime_evidence = require_list(
        manifest["non_runtime_legal_evidence"], "non_runtime_legal_evidence"
    )
    normalized_non_runtime_evidence: list[dict[str, str]] = []
    for index, raw_evidence in enumerate(non_runtime_evidence):
        label = f"non_runtime_legal_evidence[{index}]"
        evidence = require_mapping(raw_evidence, label)
        require_exact_keys(
            evidence,
            {
                "module_path",
                "module_version",
                "path",
                "sha256",
                "spdx_expression",
                "reason",
            },
            label,
        )
        module_identity = (
            require_text(evidence["module_path"], f"{label}.module_path"),
            require_text(evidence["module_version"], f"{label}.module_version"),
        )
        if module_identity not in set(identities):
            raise ProvenanceError(f"{label} must name an archived source module")
        normalized_non_runtime_evidence.append(
            {
                "module_path": module_identity[0],
                "module_version": module_identity[1],
                "path": require_relative(evidence["path"], f"{label}.path"),
                "sha256": require_sha256(evidence["sha256"], f"{label}.sha256"),
                "spdx_expression": require_text(
                    evidence["spdx_expression"], f"{label}.spdx_expression"
                ),
                "reason": require_text(evidence["reason"], f"{label}.reason"),
            }
        )
    if normalized_non_runtime_evidence != OTEL_NON_RUNTIME_LEGAL_EVIDENCE:
        raise ProvenanceError(
            "non_runtime_legal_evidence differs from the reviewed documentation exclusion"
        )

    raw_collisions = require_list(
        manifest["non_legal_name_collisions"], "non_legal_name_collisions"
    )
    non_legal_name_collisions: list[dict[str, str]] = []
    for index, raw_collision in enumerate(raw_collisions):
        label = f"non_legal_name_collisions[{index}]"
        collision = require_mapping(raw_collision, label)
        require_exact_keys(
            collision,
            {"module_path", "module_version", "path", "sha256", "reason"},
            label,
        )
        module_identity = (
            require_text(collision["module_path"], f"{label}.module_path"),
            require_text(collision["module_version"], f"{label}.module_version"),
        )
        if module_identity not in set(identities):
            raise ProvenanceError(f"{label} must name an archived source module")
        relative = require_relative(collision["path"], f"{label}.path")
        collision_name = PurePosixPath(relative).name.lower()
        if (
            not collision_name.startswith(
                (
                    "license",
                    "licence",
                    "licensing",
                    "copying",
                    "notice",
                    "copyright",
                    "patents",
                )
            )
            or PurePosixPath(relative).suffix.lower() not in NON_LEGAL_SOURCE_SUFFIXES
        ):
            raise ProvenanceError(f"{label}.path is not a reviewed legal-name collision")
        non_legal_name_collisions.append(
            {
                "module_path": module_identity[0],
                "module_version": module_identity[1],
                "path": relative,
                "sha256": require_sha256(collision["sha256"], f"{label}.sha256"),
                "reason": require_text(collision["reason"], f"{label}.reason"),
            }
        )
    collision_identities = [
        (item["module_path"], item["module_version"], item["path"])
        for item in non_legal_name_collisions
    ]
    if not collision_identities or collision_identities != sorted(set(collision_identities)):
        raise ProvenanceError("non_legal_name_collisions must be non-empty, sorted, and unique")
    collision_lines = sorted(
        f"{item['sha256']}  {item['module_path']}@{item['module_version']}/{item['path']}"
        for item in non_legal_name_collisions
    )
    collision_sha256 = hashlib.sha256(
        ("\n".join(collision_lines) + "\n").encode("utf-8")
    ).hexdigest()
    if (
        lock.get("non_legal_name_collision_count") != len(non_legal_name_collisions)
        or lock.get("non_legal_name_collision_sha256") != collision_sha256
    ):
        raise ProvenanceError(
            "versions.lock[otel] legal-name collision closure differs from the manifest"
        )

    compiled = require_mapping(manifest["compiled"], "compiled")
    target_names = {f"{build['target_os']}/{arch}" for arch in build["target_arches"]}
    require_exact_keys(compiled, target_names, "compiled")
    if (
        lock.get("target_os") != build["target_os"]
        or lock.get("target_arches") != build["target_arches"]
    ):
        raise ProvenanceError("versions.lock[otel] target platforms differ from the manifest")
    for arch in build["target_arches"]:
        target_name = f"{build['target_os']}/{arch}"
        target = require_mapping(compiled[target_name], f"compiled[{target_name!r}]")
        require_exact_keys(
            target,
            {
                "package_count",
                "package_list_sha256",
                "module_count",
                "module_list_sha256",
            },
            f"compiled[{target_name!r}]",
        )
        require_positive_integer(
            target["package_count"], f"compiled[{target_name!r}].package_count"
        )
        compiled_module_count = require_positive_integer(
            target["module_count"], f"compiled[{target_name!r}].module_count"
        )
        if compiled_module_count > len(modules):
            raise ProvenanceError(
                f"compiled[{target_name!r}].module_count exceeds the archived module closure"
            )
        require_sha256(
            target["package_list_sha256"],
            f"compiled[{target_name!r}].package_list_sha256",
        )
        require_sha256(
            target["module_list_sha256"],
            f"compiled[{target_name!r}].module_list_sha256",
        )
        lock_fields = {
            f"{arch}_compiled_package_count": target["package_count"],
            f"{arch}_compiled_package_list_sha256": target["package_list_sha256"],
            f"{arch}_compiled_dependency_count": target["module_count"],
            f"{arch}_compiled_module_list_sha256": target["module_list_sha256"],
        }
        for lock_key, expected_value in lock_fields.items():
            if lock.get(lock_key) != expected_value:
                raise ProvenanceError(f"versions.lock[otel].{lock_key} differs from the manifest")

    graph = require_mapping(manifest["graph"], "graph")
    require_exact_keys(
        graph,
        {
            "resolved_module_count",
            "downloaded_module_count",
            "module_list_sha256",
            "edge_count",
            "sha256",
        },
        "graph",
    )
    downloaded_count = require_positive_integer(
        graph["downloaded_module_count"], "graph.downloaded_module_count"
    )
    if downloaded_count != len(modules) + 1:
        raise ProvenanceError("downloaded module count must include root and every archive")
    resolved_count = require_positive_integer(
        graph["resolved_module_count"], "graph.resolved_module_count"
    )
    if resolved_count != downloaded_count + len(resolved_only_modules):
        raise ProvenanceError(
            "resolved module count must equal archived plus metadata-only closure"
        )
    require_sha256(graph["module_list_sha256"], "graph.module_list_sha256")
    require_positive_integer(graph["edge_count"], "graph.edge_count")
    require_sha256(graph["sha256"], "graph.sha256")
    graph_lock_fields = {
        "resolved_module_count": graph["resolved_module_count"],
        "downloaded_dependency_count": len(modules),
        "resolved_only_dependency_count": len(resolved_only_modules),
        "source_module_list_sha256": hashlib.sha256(
            (
                "\n".join(sorted(f"{path}@{module_version}" for path, module_version in identities))
                + "\n"
            ).encode("utf-8")
        ).hexdigest(),
        "module_list_sha256": graph["module_list_sha256"],
        "module_graph_edge_count": graph["edge_count"],
        "module_graph_sha256": graph["sha256"],
    }
    for lock_key, expected_value in graph_lock_fields.items():
        if lock.get(lock_key) != expected_value:
            raise ProvenanceError(f"versions.lock[otel].{lock_key} differs from the manifest")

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
    inventory.extend(
        {
            "ecosystem": "go-source-license-file",
            "name": f"otel-upstream/{asset['name']}",
            "version": version,
            "license": str(asset["spdx_expression"]),
        }
        for asset in upstream_assets
        if isinstance(asset, dict) and asset.get("kind") == "license"
    )
    for module in modules:
        inventory.extend(
            {
                "ecosystem": "go-source-license-file",
                "name": f"{module['path']}/{license_file['path']}",
                "version": str(module["version"]),
                "license": str(license_file["spdx_expression"]),
            }
            for license_file in validate_otel_legal_files(
                module["legal_files"], f"module {module['path']} legal_files"
            )
            if license_file["kind"] == "license"
        )
    failures = check_dependency_licenses.policy_failures(inventory, policy)
    if failures:
        raise ProvenanceError("license policy rejected source evidence: " + "; ".join(failures))
    validate_otel_dockerfile(
        input_payloads[OTEL_DOCKERFILE_PATH],
        str(inputs["deploy/compose/otel/collect-module-licenses.sh"]),
        source,
        build,
        generated,
        compiled,
        modules,
        non_legal_name_collisions,
        graph,
    )


def validate_manifest(
    manifest: dict[str, object], root: Path, *, enforce_repository_contract: bool = True
) -> None:
    if manifest.get("profile") == "otel-generated":
        if not enforce_repository_contract:
            raise ProvenanceError("the OTel profile has no test-only local mode")
        validate_otel_manifest(manifest, root)
        return
    validate_nats_manifest(
        manifest,
        root,
        enforce_repository_contract=enforce_repository_contract,
    )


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


def go_proxy_escape(value: str, label: str) -> str:
    if not value or any(character == "!" for character in value):
        raise ProvenanceError(f"{label} cannot be represented in the Go proxy cache")
    escaped: list[str] = []
    for character in value:
        if "A" <= character <= "Z":
            escaped.extend(("!", character.lower()))
        else:
            escaped.append(character)
    return "".join(escaped)


def go_proxy_metadata_path(
    module_cache: Path,
    module_path: str,
    module_version: str,
    suffix: str,
) -> Path:
    return (
        module_cache
        / "cache/download"
        / go_proxy_escape(module_path, "module path")
        / "@v"
        / f"{go_proxy_escape(module_version, 'module version')}.{suffix}"
    )


def compiled_otel_closure(
    records: list[dict[str, object]], root_module: str, label: str
) -> tuple[list[str], list[tuple[str, str]]]:
    package_paths: list[str] = []
    module_identities: set[tuple[str, str]] = set()
    for index, record in enumerate(records):
        if record.get("Error") is not None or record.get("DepsErrors"):
            raise ProvenanceError(f"{label}[{index}] contains a package resolution error")
        package_paths.append(require_text(record.get("ImportPath"), f"{label}[{index}].ImportPath"))
        raw_module = record.get("Module")
        if raw_module is None:
            continue
        module = require_mapping(raw_module, f"{label}[{index}].Module")
        if module.get("Replace") is not None or module.get("Error") is not None:
            raise ProvenanceError(f"{label}[{index}] contains a module replacement or error")
        path = require_text(module.get("Path"), f"{label}[{index}].Module.Path")
        if module.get("Main") is True:
            if path != root_module:
                raise ProvenanceError(f"{label}[{index}] has an unexpected main module")
            continue
        version = require_text(module.get("Version"), f"{label}[{index}].Module.Version")
        module_identities.add((path, version))
    if len(package_paths) != len(set(package_paths)):
        raise ProvenanceError(f"{label} contains duplicate package identities")
    return sorted(package_paths), sorted(module_identities)


def authenticated_go_mod_sums(path: Path) -> dict[tuple[str, str], str]:
    require_regular_file(path, "generated go.sum")
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except (OSError, UnicodeError) as error:
        raise ProvenanceError(f"cannot read generated go.sum: {error}") from error
    sums: dict[tuple[str, str], str] = {}
    for index, line in enumerate(lines):
        fields = line.split()
        if len(fields) != 3:
            raise ProvenanceError(f"generated go.sum line {index + 1} is malformed")
        module_path, raw_version, checksum = fields
        if not raw_version.endswith("/go.mod"):
            continue
        version = raw_version.removesuffix("/go.mod")
        identity = (module_path, version)
        if identity in sums or GO_SUM.fullmatch(checksum) is None:
            raise ProvenanceError(
                f"generated go.sum line {index + 1} has duplicate or malformed go.mod evidence"
            )
        sums[identity] = checksum
    if not sums:
        raise ProvenanceError("generated go.sum has no authenticated go.mod evidence")
    return sums


def extract_authenticated_source(
    source_archive: Path, destination: Path, source: dict[str, object]
) -> Path:
    archive_root = str(source["archive_root"])
    root_path = PurePosixPath(archive_root)
    seen: set[str] = set()
    regular_bytes = 0
    try:
        file_descriptor = open_regular_file_descriptor(source_archive, "source archive")
        with os.fdopen(file_descriptor, "rb") as original, tempfile.TemporaryFile() as archive_file:
            # Hash and extract the same private snapshot, even if the source inode changes.
            digest = hashlib.sha256()
            for chunk in iter(lambda: original.read(1024 * 1024), b""):
                if archive_file.tell() + len(chunk) > MAX_ARCHIVE_REGULAR_BYTES:
                    raise ProvenanceError("source archive snapshot exceeds the fixed byte bound")
                digest.update(chunk)
                archive_file.write(chunk)
            if digest.hexdigest() != source["archive_sha256"]:
                raise ProvenanceError("source archive hash differs from the manifest")
            archive_file.seek(0)
            with tarfile.open(fileobj=archive_file, mode="r:gz") as archive:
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


def ensure_docker_image(image: str, label: str) -> None:
    try:
        inspected = subprocess.run(
            ["docker", "image", "inspect", image],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
            timeout=30,
        )
        if inspected.returncode == 0:
            return
        pulled = subprocess.run(
            ["docker", "pull", image],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
            timeout=600,
        )
    except (OSError, subprocess.SubprocessError) as error:
        raise ProvenanceError(f"cannot acquire {label}: {error}") from error
    if pulled.returncode != 0:
        diagnostic = pulled.stderr.strip() or pulled.stdout.strip()
        raise ProvenanceError(f"cannot acquire {label}: {diagnostic}")


def run_docker_tool(
    image: str,
    entrypoint: str,
    arguments: list[str],
    *,
    mounts: list[tuple[Path, str, bool]],
    workdir: str,
    environment: dict[str, str] | None = None,
    network: bool = False,
    timeout_seconds: float = COMMAND_TIMEOUT_SECONDS,
    max_output_bytes: int = MAX_COMMAND_OUTPUT_BYTES,
) -> str:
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
    for name, value in sorted((environment or {}).items()):
        command.extend(["--env", f"{name}={value}"])
    for source, target, readonly in mounts:
        option = f"type=bind,source={source.resolve()},target={target}"
        if readonly:
            option += ",readonly"
        command.extend(["--mount", option])
    command.extend(
        [
            "--workdir",
            workdir,
            "--entrypoint",
            entrypoint,
            image,
            *arguments,
        ]
    )
    completed = run_bounded_process(
        command,
        cwd=ROOT,
        environment=os.environ.copy(),
        label=f"{entrypoint} in {image}",
        timeout_seconds=timeout_seconds,
        max_output_bytes=max_output_bytes,
    )
    if completed.returncode != 0:
        diagnostic = completed.stderr.strip() or completed.stdout.strip()
        raise ProvenanceError(f"{entrypoint} failed: {diagnostic}")
    return completed.stdout


def copy_regular_file_from_image(
    image: str, container_path: str, destination: Path, label: str
) -> None:
    container_id = ""
    try:
        created = subprocess.run(
            ["docker", "create", image],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
            timeout=30,
        )
        if created.returncode != 0:
            diagnostic = created.stderr.strip() or created.stdout.strip()
            raise ProvenanceError(f"cannot create {label} extraction container: {diagnostic}")
        container_id = created.stdout.strip()
        if re.fullmatch(r"[0-9a-f]{64}", container_id) is None:
            raise ProvenanceError(f"{label} extraction returned an invalid container identity")
        copied = subprocess.run(
            ["docker", "cp", f"{container_id}:{container_path}", str(destination)],
            cwd=ROOT,
            check=False,
            capture_output=True,
            text=True,
            timeout=60,
        )
        if copied.returncode != 0:
            diagnostic = copied.stderr.strip() or copied.stdout.strip()
            raise ProvenanceError(f"cannot extract {label}: {diagnostic}")
        require_regular_file(destination, label)
        destination.chmod(0o555)
    except (OSError, subprocess.SubprocessError) as error:
        raise ProvenanceError(f"cannot extract {label}: {error}") from error
    finally:
        if container_id:
            subprocess.run(
                ["docker", "container", "rm", container_id],
                cwd=ROOT,
                check=False,
                capture_output=True,
                text=True,
                timeout=30,
            )


def run_otel_go(
    arguments: list[str],
    *,
    source: dict[str, object],
    generated_root: Path,
    module_cache: Path,
    network: bool = False,
    readonly_source: bool = False,
    readonly_cache: bool = False,
    extra_mounts: list[tuple[Path, str, bool]] | None = None,
    extra_environment: dict[str, str] | None = None,
) -> str:
    go_environment = {
        "GOAUTH": "off",
        "GOENV": "off",
        "GOCACHE": "/tmp/go-build" if readonly_cache else "/gomodcache/.build-cache",
        "GOINSECURE": "none",
        "GOMAXPROCS": "1",
        "GOMODCACHE": "/gomodcache",
        "GONOPROXY": "none",
        "GONOSUMDB": "none",
        "GOPRIVATE": "none",
        "GOPROXY": (str(source["proxy"]) if network else "file:///gomodcache/cache/download"),
        "GOSUMDB": str(source["sumdb"]) if network else "off",
        "GOTOOLCHAIN": "local",
        "GOWORK": "off",
        "HOME": "/tmp",
    }
    if readonly_source or readonly_cache:
        go_environment["GOFLAGS"] = "-mod=readonly"
    if extra_environment:
        go_environment.update(extra_environment)
    return run_docker_tool(
        str(source["go_builder_image"]),
        "/usr/local/go/bin/go",
        arguments,
        mounts=[
            (generated_root, "/source", readonly_source),
            (module_cache, "/gomodcache", readonly_cache),
            *(extra_mounts or []),
        ],
        workdir="/source",
        environment=go_environment,
        network=network,
    )


def authenticate_resolved_only_modules(
    identities: set[tuple[str, str]],
    *,
    source: dict[str, object],
    generated_root: Path,
    module_cache: Path,
) -> dict[tuple[str, str], dict[str, object]]:
    if not identities:
        return {}
    records = parse_json_stream(
        run_otel_go(
            [
                "mod",
                "download",
                "-json",
                *[f"{path}@{version}" for path, version in sorted(identities)],
            ],
            source=source,
            generated_root=generated_root,
            module_cache=module_cache,
            network=True,
        ),
        "resolved-only Go checksum-database authentication",
    )
    observed: dict[tuple[str, str], dict[str, object]] = {}
    for index, record in enumerate(records):
        label = f"resolved-only authentication[{index}]"
        if record.get("Error") is not None or record.get("Replace") is not None:
            raise ProvenanceError(f"{label} contains a replacement or error")
        identity = (
            require_text(record.get("Path"), f"{label}.Path"),
            require_text(record.get("Version"), f"{label}.Version"),
        )
        if identity in observed:
            raise ProvenanceError("resolved-only authentication identities are duplicated")
        for field in ("Sum", "GoModSum"):
            if GO_SUM.fullmatch(require_text(record.get(field), f"{label}.{field}")) is None:
                raise ProvenanceError(f"{label}.{field} must be a Go h1 checksum")
        require_text(record.get("Info"), f"{label}.Info")
        require_text(record.get("GoMod"), f"{label}.GoMod")
        observed[identity] = record
    if set(observed) != identities:
        raise ProvenanceError("resolved-only authentication identities differ")
    return observed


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
        completed = run_bounded_process(
            command,
            cwd=cwd,
            environment=environment,
            label="Go provenance tool",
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
    completed = run_bounded_process(
        command,
        cwd=cwd,
        environment=os.environ.copy(),
        label="replayed Go binary",
        timeout_seconds=60,
        max_output_bytes=4 * 1024 * 1024,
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


def observed_license_files(
    root: Path, *, excluded_paths: set[str] | None = None
) -> list[dict[str, str]]:
    excluded = excluded_paths or set()
    files: list[dict[str, str]] = []
    for path in root.rglob("*"):
        name = path.name.lower()
        if not name.startswith(
            ("license", "licence", "licensing", "copying", "notice", "copyright", "patents")
        ):
            continue
        if path.suffix.lower() in NON_LEGAL_SOURCE_SUFFIXES:
            continue
        if path.is_symlink():
            raise ProvenanceError(f"license evidence must not be a symbolic link: {path}")
        if not path.is_file():
            continue
        try:
            relative = path.relative_to(root).as_posix()
        except ValueError as error:
            raise ProvenanceError(f"license evidence escapes source root: {path}") from error
        if relative in excluded:
            continue
        files.append({"path": relative, "sha256": sha256_file(path)})
    return sorted(files, key=lambda item: item["path"])


def observed_non_legal_name_collisions(root: Path) -> list[dict[str, str]]:
    collisions: list[dict[str, str]] = []
    for path in root.rglob("*"):
        name = path.name.lower()
        if (
            not name.startswith(
                (
                    "license",
                    "licence",
                    "licensing",
                    "copying",
                    "notice",
                    "copyright",
                    "patents",
                )
            )
            or path.suffix.lower() not in NON_LEGAL_SOURCE_SUFFIXES
        ):
            continue
        if path.is_symlink():
            raise ProvenanceError(f"legal-name collision must not be a symbolic link: {path}")
        if not path.is_file():
            continue
        try:
            relative = path.relative_to(root).as_posix()
        except ValueError as error:
            raise ProvenanceError(f"legal-name collision escapes source root: {path}") from error
        collisions.append({"path": relative, "sha256": sha256_file(path)})
    return sorted(collisions, key=lambda item: item["path"])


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


def verify_generated_otel(manifest: dict[str, object]) -> None:
    source = require_mapping(manifest["source"], "source")
    build = require_mapping(manifest["build"], "build")
    generated = require_mapping(manifest["generated"], "generated")
    graph = require_mapping(manifest["graph"], "graph")
    repository_inputs = require_mapping(manifest["repository_inputs"], "repository_inputs")
    validate_local_docker()
    ensure_docker_image(str(source["ocb_image"]), "the digest-pinned OCB generator")
    ensure_docker_image(str(source["go_builder_image"]), "the digest-pinned Go builder")
    for index, raw_asset in enumerate(
        require_list(source["upstream_assets"], "source.upstream_assets")
    ):
        asset = require_mapping(raw_asset, f"source.upstream_assets[{index}]")
        url = str(asset["url"])
        try:
            with urlopen(
                Request(url, headers={"User-Agent": "engram-provenance/1"}), timeout=30
            ) as response:
                if response.geturl() != url:
                    raise ProvenanceError(f"upstream asset redirected: {asset['name']}")
                payload = response.read(4 * 1024 * 1024 + 1)
        except ProvenanceError:
            raise
        except (OSError, ValueError) as error:
            raise ProvenanceError(
                f"cannot fetch upstream asset {asset['name']}: {error}"
            ) from error
        if len(payload) > 4 * 1024 * 1024:
            raise ProvenanceError(f"upstream asset is unexpectedly large: {asset['name']}")
        if hashlib.sha256(payload).hexdigest() != asset["sha256"]:
            raise ProvenanceError(f"upstream asset hash differs: {asset['name']}")

    with tempfile.TemporaryDirectory(prefix="engram-otel-provenance-") as temporary:
        temporary_root = Path(temporary)
        generator_root = temporary_root / "generator"
        generator_root.mkdir()
        module_cache = temporary_root / "module-cache"
        module_cache.mkdir()
        ocb_binary = temporary_root / "ocb"
        copy_regular_file_from_image(
            str(source["ocb_image"]),
            "/usr/local/bin/ocb",
            ocb_binary,
            "digest-pinned OCB binary",
        )
        builder_config_payload = read_authenticated_file_bytes(
            ROOT / "deploy/compose/otel/builder-config.yaml",
            "OTel builder config",
            str(repository_inputs["deploy/compose/otel/builder-config.yaml"]),
        )
        (generator_root / "builder-config.yaml").write_bytes(builder_config_payload)
        module_license_collector = temporary_root / "collect-module-licenses.sh"
        module_license_collector.write_bytes(
            read_authenticated_file_bytes(
                ROOT / "deploy/compose/otel/collect-module-licenses.sh",
                "OTel module-license collector",
                str(repository_inputs["deploy/compose/otel/collect-module-licenses.sh"]),
            )
        )
        module_license_collector.chmod(0o555)
        run_docker_tool(
            str(source["go_builder_image"]),
            "/ocb",
            ["--skip-compilation", "--config", "/src/builder-config.yaml"],
            mounts=[
                (generator_root, "/src", False),
                (module_cache, "/gomodcache", False),
                (ocb_binary, "/ocb", True),
            ],
            workdir="/src",
            environment={
                "GOAUTH": "off",
                "GOENV": "off",
                "GOCACHE": "/gomodcache/.ocb-build-cache",
                "GOINSECURE": "none",
                "GOMAXPROCS": "1",
                "GOMODCACHE": "/gomodcache",
                "GONOPROXY": "none",
                "GONOSUMDB": "none",
                "GOPRIVATE": "none",
                "GOPROXY": str(source["proxy"]),
                "GOSUMDB": str(source["sumdb"]),
                "GOTOOLCHAIN": "local",
                "GOWORK": "off",
                "HOME": "/tmp",
            },
            network=True,
        )
        generated_root = generator_root / str(build["generated_root"])
        if not generated_root.is_dir() or generated_root.is_symlink():
            raise ProvenanceError("OCB did not produce a regular generated source directory")

        version_output = run_otel_go(
            ["version"],
            source=source,
            generated_root=generated_root,
            module_cache=module_cache,
        ).strip()
        if not version_output.startswith(f"go version {source['go_version']} "):
            raise ProvenanceError(
                f"Go toolchain differs: expected {source['go_version']}, got {version_output}"
            )
        run_otel_go(
            ["mod", "edit", f"-require=golang.org/x/mod@v{build['x_mod_version']}"],
            source=source,
            generated_root=generated_root,
            module_cache=module_cache,
        )
        run_otel_go(
            ["mod", "tidy"],
            source=source,
            generated_root=generated_root,
            module_cache=module_cache,
            network=True,
        )

        no_argument_downloads = parse_json_stream(
            run_otel_go(
                ["mod", "download", "-json"],
                source=source,
                generated_root=generated_root,
                module_cache=module_cache,
                network=True,
            ),
            "go mod download",
        )
        network_compiled: dict[str, tuple[list[str], list[tuple[str, str]]]] = {}
        compiled_module_identity_union: set[tuple[str, str]] = set()
        for arch in build["target_arches"]:
            target_name = f"{build['target_os']}/{arch}"
            label = f"networked {target_name} compiled package closure"
            compiled_records = parse_json_stream(
                run_otel_go(
                    [
                        "list",
                        "-deps",
                        "-tags",
                        str(build["build_tags"][0]),
                        "-json",
                        str(build["package"]),
                    ],
                    source=source,
                    generated_root=generated_root,
                    module_cache=module_cache,
                    network=True,
                    extra_environment={
                        "CGO_ENABLED": "0",
                        "GOOS": str(build["target_os"]),
                        "GOARCH": str(arch),
                    },
                ),
                label,
            )
            compiled_packages, compiled_module_identities = compiled_otel_closure(
                compiled_records,
                str(build["module"]),
                label,
            )
            network_compiled[target_name] = (
                compiled_packages,
                compiled_module_identities,
            )
            compiled_module_identity_union.update(compiled_module_identities)
        no_argument_identities = {
            (str(record.get("Path", "")), str(record.get("Version", "")))
            for record in no_argument_downloads
        }
        if any(not all(identity) for identity in no_argument_identities):
            raise ProvenanceError("go mod download returned an incomplete module identity")
        network_list_records = parse_json_stream(
            run_otel_go(
                ["list", "-m", "-json", "all"],
                source=source,
                generated_root=generated_root,
                module_cache=module_cache,
                network=True,
            ),
            "networked resolved module closure",
        )
        network_dependency_identities: set[tuple[str, str]] = set()
        source_identities: set[tuple[str, str]] = set()
        for index, record in enumerate(network_list_records):
            if record.get("Replace") is not None or record.get("Error") is not None:
                raise ProvenanceError(
                    f"networked resolved module closure[{index}] contains a replacement or error"
                )
            if record.get("Main") is True:
                continue
            identity = (
                require_text(
                    record.get("Path"),
                    f"networked resolved module closure[{index}].Path",
                ),
                require_text(
                    record.get("Version"),
                    f"networked resolved module closure[{index}].Version",
                ),
            )
            if identity in network_dependency_identities:
                raise ProvenanceError(
                    "networked resolved module closure contains a duplicate identity"
                )
            network_dependency_identities.add(identity)
            if record.get("Dir") is not None:
                source_identities.add(identity)
        if not no_argument_identities.issubset(source_identities):
            raise ProvenanceError(
                "a no-argument download is absent from the materialized source closure"
            )
        if not compiled_module_identity_union.issubset(source_identities):
            raise ProvenanceError(
                "a compiled module is absent from the materialized source closure"
            )
        additional_identities = sorted(source_identities.difference(no_argument_identities))
        additional_downloads: list[dict[str, object]] = []
        if additional_identities:
            additional_downloads = parse_json_stream(
                run_otel_go(
                    [
                        "mod",
                        "download",
                        "-json",
                        *[f"{path}@{version}" for path, version in additional_identities],
                    ],
                    source=source,
                    generated_root=generated_root,
                    module_cache=module_cache,
                    network=True,
                ),
                "go mod download materialized source closure",
            )
        download_records = [*no_argument_downloads, *additional_downloads]
        resolved_only_downloads = authenticate_resolved_only_modules(
            network_dependency_identities.difference(source_identities),
            source=source,
            generated_root=generated_root,
            module_cache=module_cache,
        )
        run_otel_go(
            ["mod", "graph"],
            source=source,
            generated_root=generated_root,
            module_cache=module_cache,
            network=True,
        )
        expected_generated_files = require_mapping(generated["files"], "generated.files")
        observed_generated_paths: list[str] = []
        for path in generated_root.rglob("*"):
            if path.is_symlink():
                raise ProvenanceError(f"generated source must not contain a symbolic link: {path}")
            if path.is_file():
                observed_generated_paths.append(path.relative_to(generated_root).as_posix())
        if sorted(observed_generated_paths) != sorted(expected_generated_files):
            raise ProvenanceError("generated source file set differs from the manifest")
        for relative, expected_hash in expected_generated_files.items():
            path = generated_root / str(relative)
            require_regular_file(path, f"generated source {relative}")
            actual_hash = sha256_file(path)
            if actual_hash != expected_hash:
                raise ProvenanceError(
                    f"generated source hash differs: {relative}: "
                    f"expected={expected_hash}, actual={actual_hash}"
                )
        run_otel_go(
            ["mod", "verify"],
            source=source,
            generated_root=generated_root,
            module_cache=module_cache,
            readonly_source=True,
            readonly_cache=True,
        )

        compiled_contract = require_mapping(manifest["compiled"], "compiled")
        offline_compiled_module_union: set[tuple[str, str]] = set()
        for arch in build["target_arches"]:
            target_name = f"{build['target_os']}/{arch}"
            label = f"offline {target_name} compiled package closure"
            offline_compiled_records = parse_json_stream(
                run_otel_go(
                    [
                        "list",
                        "-deps",
                        "-tags",
                        str(build["build_tags"][0]),
                        "-json",
                        str(build["package"]),
                    ],
                    source=source,
                    generated_root=generated_root,
                    module_cache=module_cache,
                    readonly_source=True,
                    readonly_cache=True,
                    extra_environment={
                        "CGO_ENABLED": "0",
                        "GOOS": str(build["target_os"]),
                        "GOARCH": str(arch),
                    },
                ),
                label,
            )
            offline_packages, offline_compiled_modules = compiled_otel_closure(
                offline_compiled_records,
                str(build["module"]),
                label,
            )
            if (offline_packages, offline_compiled_modules) != network_compiled[target_name]:
                raise ProvenanceError(
                    f"{target_name} offline compiled closure differs after cache priming"
                )
            target_contract = require_mapping(
                compiled_contract[target_name], f"compiled[{target_name!r}]"
            )
            normalized_packages = "\n".join(offline_packages) + "\n"
            normalized_compiled_modules = (
                "\n".join(sorted(f"{path}@{version}" for path, version in offline_compiled_modules))
                + "\n"
            )
            if (
                len(offline_packages) != target_contract["package_count"]
                or hashlib.sha256(normalized_packages.encode("utf-8")).hexdigest()
                != target_contract["package_list_sha256"]
                or len(offline_compiled_modules) != target_contract["module_count"]
                or hashlib.sha256(normalized_compiled_modules.encode("utf-8")).hexdigest()
                != target_contract["module_list_sha256"]
            ):
                raise ProvenanceError(
                    f"{target_name} compiled package or module closure differs from the manifest"
                )
            offline_compiled_module_union.update(offline_compiled_modules)

        module_list = run_otel_go(
            ["list", "-m", "all"],
            source=source,
            generated_root=generated_root,
            module_cache=module_cache,
            readonly_source=True,
            readonly_cache=True,
        )
        module_lines = [line for line in module_list.splitlines() if line]
        normalized_module_list = "\n".join(module_lines) + "\n"
        if (
            len(module_lines) != graph["resolved_module_count"]
            or hashlib.sha256(normalized_module_list.encode("utf-8")).hexdigest()
            != graph["module_list_sha256"]
        ):
            raise ProvenanceError("resolved module list differs from the manifest")

        list_records = parse_json_stream(
            run_otel_go(
                ["list", "-m", "-json", "all"],
                source=source,
                generated_root=generated_root,
                module_cache=module_cache,
                readonly_source=True,
                readonly_cache=True,
            ),
            "go list -m -json all",
        )
        for record in list_records:
            if record.get("Replace") is not None or record.get("Error") is not None:
                raise ProvenanceError("resolved module graph contains a replacement or error")
        if len(list_records) != graph["resolved_module_count"]:
            raise ProvenanceError("resolved module count differs from the manifest")
        main_records = [record for record in list_records if record.get("Main") is True]
        if len(main_records) != 1 or main_records[0].get("Path") != build["module"]:
            raise ProvenanceError("generated root module differs from the manifest")
        listed_dependencies = {
            (str(record.get("Path", "")), str(record.get("Version", ""))): record
            for record in list_records
            if record.get("Main") is not True
        }
        if set(listed_dependencies) != network_dependency_identities:
            raise ProvenanceError("offline resolved module identities differ after cache priming")
        downloaded_dependencies: dict[tuple[str, str], dict[str, object]] = {}
        for record in download_records:
            if record.get("Error") is not None or record.get("Replace") is not None:
                raise ProvenanceError("downloaded module graph contains a replacement or error")
            identity = (str(record.get("Path", "")), str(record.get("Version", "")))
            if not all(identity) or identity in downloaded_dependencies:
                raise ProvenanceError("downloaded module identities must be complete and unique")
            downloaded_dependencies[identity] = record
        if not set(downloaded_dependencies).issubset(listed_dependencies):
            raise ProvenanceError("a downloaded module is absent from the resolved graph")
        if len(downloaded_dependencies) + 1 != graph["downloaded_module_count"]:
            raise ProvenanceError(
                "downloaded module count differs from the manifest: "
                f"observed={len(downloaded_dependencies) + 1}, "
                f"expected={graph['downloaded_module_count']}"
            )
        listed_source_identities = set(downloaded_dependencies)
        if listed_source_identities != source_identities:
            raise ProvenanceError("authenticated source module identities differ after replay")
        if set(resolved_only_downloads) != set(listed_dependencies).difference(
            listed_source_identities
        ):
            raise ProvenanceError("authenticated resolved-only identities differ after replay")

        context = GoReplayContext(
            runner="docker",
            source_root=generated_root,
            module_cache=module_cache,
            source={"builder_image": source["go_builder_image"]},
        )
        excluded_evidence_by_module: dict[tuple[str, str], list[dict[str, str]]] = {}
        for evidence in OTEL_NON_RUNTIME_LEGAL_EVIDENCE:
            excluded_evidence_by_module.setdefault(
                (evidence["module_path"], evidence["module_version"]), []
            ).append(evidence)
        observed_modules: list[dict[str, object]] = []
        observed_collisions: list[dict[str, str]] = []
        for identity in sorted(downloaded_dependencies):
            download = downloaded_dependencies[identity]
            listed = listed_dependencies[identity]
            for field in ("Sum", "GoModSum"):
                listed_value = listed.get(field)
                if listed_value is not None and download.get(field) != listed_value:
                    raise ProvenanceError(f"listed/downloaded {identity} {field} differs")
            module_dir = cache_path(
                download.get("Dir"),
                context=context,
                label=f"{identity} Dir",
            )
            excluded_evidence = excluded_evidence_by_module.get(identity, [])
            for evidence in excluded_evidence:
                evidence_path = module_dir / evidence["path"]
                require_regular_file(
                    evidence_path,
                    f"non-runtime legal evidence {identity} {evidence['path']}",
                )
                if sha256_file(evidence_path) != evidence["sha256"]:
                    raise ProvenanceError(
                        f"non-runtime legal evidence hash differs: {identity} {evidence['path']}"
                    )
            observed_modules.append(
                {
                    "path": identity[0],
                    "version": identity[1],
                    "sum": download.get("Sum"),
                    "go_mod_sum": download.get("GoModSum"),
                    "info_semantic_sha256": go_info_semantic_sha256(
                        cache_path(download.get("Info"), context=context, label=f"{identity} Info"),
                        f"{identity} Info",
                        identity[1],
                    ),
                    "go_mod_sha256": sha256_file(
                        cache_path(
                            download.get("GoMod"), context=context, label=f"{identity} GoMod"
                        )
                    ),
                    "zip_sha256": sha256_file(
                        cache_path(download.get("Zip"), context=context, label=f"{identity} Zip")
                    ),
                    "legal_files": observed_license_files(
                        module_dir,
                        excluded_paths={evidence["path"] for evidence in excluded_evidence},
                    ),
                }
            )
            observed_collisions.extend(
                {
                    "module_path": identity[0],
                    "module_version": identity[1],
                    "path": collision["path"],
                    "sha256": collision["sha256"],
                }
                for collision in observed_non_legal_name_collisions(module_dir)
            )
        expected_modules = [
            {
                "path": module["path"],
                "version": module["version"],
                "sum": module["sum"],
                "go_mod_sum": module["go_mod_sum"],
                "info_semantic_sha256": module["info_semantic_sha256"],
                "go_mod_sha256": module["go_mod_sha256"],
                "zip_sha256": module["zip_sha256"],
                "legal_files": [
                    {"path": str(legal_file["path"]), "sha256": str(legal_file["sha256"])}
                    for legal_file in validate_otel_legal_files(
                        module["legal_files"], f"module {module['path']} legal_files"
                    )
                ],
            }
            for module in require_list(manifest["modules"], "modules")
            if isinstance(module, dict)
        ]
        if observed_modules != expected_modules:
            if len(observed_modules) != len(expected_modules):
                raise ProvenanceError(
                    "module evidence count differs from the generated source graph: "
                    f"observed={len(observed_modules)}, expected={len(expected_modules)}"
                )
            for observed_module, expected_module in zip(
                observed_modules, expected_modules, strict=True
            ):
                if observed_module == expected_module:
                    continue
                identity = f"{expected_module['path']}@{expected_module['version']}"
                differing_fields = sorted(
                    key
                    for key in expected_module
                    if observed_module.get(key) != expected_module.get(key)
                )
                raise ProvenanceError(
                    "module evidence differs from the generated source graph at "
                    f"{identity}: fields={differing_fields}"
                )
            raise ProvenanceError(
                "module evidence ordering differs from the generated source graph"
            )
        expected_collisions = [
            {
                "module_path": str(collision["module_path"]),
                "module_version": str(collision["module_version"]),
                "path": str(collision["path"]),
                "sha256": str(collision["sha256"]),
            }
            for collision in require_list(
                manifest["non_legal_name_collisions"], "non_legal_name_collisions"
            )
            if isinstance(collision, dict)
        ]
        if observed_collisions != expected_collisions:
            raise ProvenanceError(
                "legal-name collision evidence differs from the generated source graph"
            )
        if not offline_compiled_module_union.issubset(downloaded_dependencies):
            raise ProvenanceError("a compiled module is absent from the archived source closure")

        go_mod_sums = authenticated_go_mod_sums(generated_root / "go.sum")
        observed_resolved_only: list[dict[str, object]] = []
        for identity in sorted(set(listed_dependencies).difference(listed_source_identities)):
            download = resolved_only_downloads[identity]
            info_path = cache_path(
                download.get("Info"),
                context=context,
                label=f"resolved-only module {identity} Info",
            )
            go_mod_path = cache_path(
                download.get("GoMod"),
                context=context,
                label=f"resolved-only module {identity} GoMod",
            )
            info_label = f"resolved-only module {identity} info"
            go_mod_label = f"resolved-only module {identity} go.mod"
            info_payload = read_regular_file_bytes(info_path, info_label)
            go_mod_payload = read_regular_file_bytes(go_mod_path, go_mod_label)
            go_mod_sum = resolved_only_go_mod_sum_bytes(
                go_mod_payload,
                f"resolved-only module {identity}",
                str(download["GoModSum"]),
            )
            retained_go_mod_sum = go_mod_sums.get(identity)
            if retained_go_mod_sum is not None and retained_go_mod_sum != go_mod_sum:
                raise ProvenanceError(
                    f"resolved-only module {identity} generated go.sum evidence differs"
                )
            observed_resolved_only.append(
                {
                    "path": identity[0],
                    "version": identity[1],
                    "go_mod_sum": go_mod_sum,
                    "info_semantic_sha256": go_info_semantic_sha256_bytes(
                        info_payload,
                        info_label,
                        identity[1],
                    ),
                    "go_mod_sha256": hashlib.sha256(go_mod_payload).hexdigest(),
                }
            )
        expected_resolved_only = [
            {
                "path": module["path"],
                "version": module["version"],
                "go_mod_sum": module["go_mod_sum"],
                "info_semantic_sha256": module["info_semantic_sha256"],
                "go_mod_sha256": module["go_mod_sha256"],
            }
            for module in require_list(manifest["resolved_only_modules"], "resolved_only_modules")
            if isinstance(module, dict)
        ]
        if observed_resolved_only != expected_resolved_only:
            raise ProvenanceError("resolved-only metadata differs from the manifest")

        graph_lines = run_otel_go(
            ["mod", "graph"],
            source=source,
            generated_root=generated_root,
            module_cache=module_cache,
            readonly_source=True,
            readonly_cache=True,
        ).splitlines()
        normalized_graph = "\n".join(sorted(graph_lines)) + "\n"
        if (
            len(graph_lines) != graph["edge_count"]
            or hashlib.sha256(normalized_graph.encode("utf-8")).hexdigest() != graph["sha256"]
        ):
            raise ProvenanceError("module graph differs from the manifest")

        legal_bundle = temporary_root / "legal-bundle"
        legal_bundle.mkdir()
        manifest_modules = [
            module
            for module in require_list(manifest["modules"], "modules")
            if isinstance(module, dict)
        ]
        source_module_lines = sorted(
            f"{module['path']}@{module['version']}" for module in manifest_modules
        )
        source_module_sha256 = hashlib.sha256(
            ("\n".join(source_module_lines) + "\n").encode("utf-8")
        ).hexdigest()
        expected_bundle = {
            f"{module['path']}@{module['version']}/{license_file['path']}": str(
                license_file["sha256"]
            )
            for module in manifest_modules
            for license_file in require_list(
                module["legal_files"], f"module {module['path']} legal_files"
            )
            if isinstance(license_file, dict)
        }
        legal_bundle_lines = sorted(
            f"{digest}  {relative}" for relative, digest in expected_bundle.items()
        )
        legal_bundle_sha256 = hashlib.sha256(
            ("\n".join(legal_bundle_lines) + "\n").encode("utf-8")
        ).hexdigest()
        collision_lines = sorted(
            f"{collision['sha256']}  {collision['module_path']}@"
            f"{collision['module_version']}/{collision['path']}"
            for collision in expected_collisions
        )
        collision_sha256 = hashlib.sha256(
            ("\n".join(collision_lines) + "\n").encode("utf-8")
        ).hexdigest()
        go_environment = {
            "GOAUTH": "off",
            "GOENV": "off",
            "GOCACHE": "/tmp/go-build",
            "GOMODCACHE": "/gomodcache",
            "GONOPROXY": "none",
            "GONOSUMDB": "none",
            "GOPRIVATE": "none",
            "GOPROXY": "file:///gomodcache/cache/download",
            "GOSUMDB": "off",
            "GOTOOLCHAIN": "local",
            "GOWORK": "off",
            "HOME": "/tmp",
            "GOFLAGS": "-mod=readonly",
        }
        run_docker_tool(
            str(source["go_builder_image"]),
            "/bin/sh",
            [
                "/collector",
                "/bundle",
                str(len(manifest_modules)),
                source_module_sha256,
                str(len(expected_bundle)),
                legal_bundle_sha256,
                str(len(expected_collisions)),
                collision_sha256,
            ],
            mounts=[
                (generated_root, "/source", True),
                (module_cache, "/gomodcache", True),
                (legal_bundle, "/bundle", False),
                (module_license_collector, "/collector", True),
            ],
            workdir="/source",
            environment=go_environment,
        )
        for path in legal_bundle.rglob("*"):
            if path.is_symlink():
                raise ProvenanceError(f"runtime legal bundle contains a symbolic link: {path}")
        observed_bundle = {
            path.relative_to(legal_bundle).as_posix(): sha256_file(path)
            for path in legal_bundle.rglob("*")
            if path.is_file() and not path.is_symlink()
        }
        if observed_bundle != expected_bundle:
            raise ProvenanceError("runtime dependency legal bundle differs from the manifest")

        build_output = temporary_root / "build-output"
        build_output.mkdir()
        native_arch = run_otel_go(
            ["env", "GOARCH"],
            source=source,
            generated_root=generated_root,
            module_cache=module_cache,
            readonly_source=True,
            readonly_cache=True,
        ).strip()
        if native_arch not in build["target_arches"]:
            raise ProvenanceError(f"Go builder native architecture is unsupported: {native_arch}")
        for arch in build["target_arches"]:
            target_name = f"{build['target_os']}/{arch}"
            output_name = f"{build['output']}-{arch}"
            binary_container_path = f"/out/{output_name}"
            run_otel_go(
                [
                    "build",
                    "-p=1",
                    "-buildvcs=false",
                    "-trimpath",
                    "-tags",
                    str(build["build_tags"][0]),
                    "-ldflags",
                    str(build["ldflags"]),
                    "-o",
                    binary_container_path,
                    str(build["package"]),
                ],
                source=source,
                generated_root=generated_root,
                module_cache=module_cache,
                readonly_source=True,
                readonly_cache=True,
                extra_mounts=[(build_output, "/out", False)],
                extra_environment={
                    "CGO_ENABLED": "0",
                    "GOMAXPROCS": "1",
                    "GOOS": str(build["target_os"]),
                    "GOARCH": str(arch),
                },
            )
            binary_path = build_output / output_name
            require_regular_file(binary_path, f"replayed {target_name} OTel binary")
            binary_metadata = run_otel_go(
                ["version", "-m", binary_container_path],
                source=source,
                generated_root=generated_root,
                module_cache=module_cache,
                readonly_source=True,
                readonly_cache=True,
                extra_mounts=[(build_output, "/out", True)],
            )
            if str(source["go_version"]) not in binary_metadata:
                raise ProvenanceError(
                    f"built {target_name} binary Go toolchain differs from the manifest"
                )
            if f"build\tGOOS={build['target_os']}" not in binary_metadata:
                raise ProvenanceError(f"built {target_name} binary GOOS differs")
            if f"build\tGOARCH={arch}" not in binary_metadata:
                raise ProvenanceError(f"built {target_name} binary GOARCH differs")
            if "golang.org/x/mod" in binary_metadata:
                raise ProvenanceError(
                    f"build-only x/mod must not be linked into the {target_name} OTel binary"
                )
            if arch == native_arch:
                version_output = run_docker_tool(
                    str(source["go_builder_image"]),
                    binary_container_path,
                    [str(argument) for argument in build["version_arguments"]],
                    mounts=[(build_output, "/out", True)],
                    workdir="/out",
                ).strip()
                if version_output != build["expected_version"]:
                    raise ProvenanceError(
                        f"built {target_name} binary version differs from the manifest"
                    )
        post_build_paths: list[str] = []
        for path in generated_root.rglob("*"):
            if path.is_symlink():
                raise ProvenanceError(f"post-build generated source has a symbolic link: {path}")
            if path.is_file():
                post_build_paths.append(path.relative_to(generated_root).as_posix())
        if sorted(post_build_paths) != sorted(expected_generated_files):
            raise ProvenanceError("post-build generated source file set differs")
        for relative, expected_hash in expected_generated_files.items():
            path = generated_root / str(relative)
            require_regular_file(path, f"post-build generated source {relative}")
            if sha256_file(path) != expected_hash:
                raise ProvenanceError(f"post-build generated source hash differs: {relative}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--manifest", type=Path, required=True)
    parser.add_argument("--source-archive", type=Path)
    parser.add_argument("--replay-generated", action="store_true")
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
        is_otel = manifest.get("profile") == "otel-generated"
        if is_otel and (arguments.source_archive is not None or arguments.test_local_runner):
            raise ProvenanceError("the OTel profile rejects source archives and test-local replay")
        if not is_otel and arguments.replay_generated:
            raise ProvenanceError("--replay-generated is valid only for the OTel profile")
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
        if arguments.replay_generated:
            verify_generated_otel(manifest)
    except ProvenanceError as error:
        print(f"Go module provenance verification failed: {error}", file=sys.stderr)
        return 1
    modules = require_list(manifest["modules"], "modules")
    if arguments.replay_generated:
        suffix = " with authoritative generated source/build replay"
    elif arguments.test_local_runner:
        suffix = " with TEST-ONLY non-authoritative local replay"
    elif arguments.source_archive is not None:
        suffix = " with authoritative source/build replay"
    else:
        suffix = ""
    print(f"Go module provenance manifest passed for {len(modules) + 1} modules{suffix}.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
