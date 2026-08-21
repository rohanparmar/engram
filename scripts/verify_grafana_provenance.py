#!/usr/bin/env python3
"""Validate the checksum-bound Grafana source and closure decision contract.

The static mode proves that the repository still describes the exact source,
workspace, Go graph, Yarn lock, and discovered source notices that were
reviewed.  Release admission is intentionally a separate command: it remains
closed while the transitive license/notice receipts and the AGPL decision are
open.
"""

from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import re
import stat
import tarfile
import tempfile
import tomllib
from typing import Any

from dockerfile_contract import (
    dockerfile_instruction_failures,
)
from verify_go_module_provenance import (
    GoReplayContext,
    ProvenanceError as GoReplayError,
    ensure_builder_image,
    run_go,
    validate_local_docker,
)


ROOT = Path(__file__).resolve().parents[1]
MANIFEST_PATH = "config/grafana-provenance.json"
LOCK_PATH = "versions.lock"
DOCKERFILE_PATH = "deploy/compose/grafana/Dockerfile"
POLICY_PATH = "config/license-policy.json"
SHA256 = re.compile(r"[0-9a-f]{64}\Z")
GIT_COMMIT = re.compile(r"[0-9a-f]{40}\Z")
DIGEST = re.compile(r"docker\.io/[^@\s]+@sha256:[0-9a-f]{64}\Z")
MAX_ARCHIVE_BYTES = 128 * 1024 * 1024
MAX_ARCHIVE_MEMBERS = 50_000
MAX_ARCHIVE_REGULAR_BYTES = 512 * 1024 * 1024
MAX_REQUIRED_FILE_BYTES = 32 * 1024 * 1024
LEGAL_ASSET_BASENAME = re.compile(
    r"^(?:LICENSE|LICENCE|LICENSING|COPYING|NOTICE|COPYRIGHT)(?:$|[._-])"
)

SOURCE_FILE_PATHS = {
    "license_sha256": "LICENSE",
    "licensing_sha256": "LICENSING.md",
    "notice_sha256": "NOTICE.md",
    "go_mod_sha256": "go.mod",
    "go_sum_sha256": "go.sum",
    "go_work_sha256": "go.work",
    "go_work_sum_sha256": "go.work.sum",
    "package_json_sha256": "package.json",
    "yarn_lock_sha256": "yarn.lock",
    "yarnrc_sha256": ".yarnrc.yml",
    "yarn_release_sha256": ".yarn/releases/yarn-4.15.0.cjs",
    "sample_ini_sha256": "conf/sample.ini",
    "webpack_config_sha256": "scripts/webpack/webpack.prod.ts",
}
LOCK_FILE_FIELDS = {field: f"source_{field}" for field in SOURCE_FILE_PATHS}
LOCK_FILE_FIELDS["yarn_release_sha256"] = "source_yarn_cjs_sha256"

EXPECTED_ASSET_EXPRESSIONS = {
    "LICENSE": "AGPL-3.0-only",
    "LICENSING.md": "AGPL-3.0-only",
    "packages/get-document/LICENSE": "MIT",
    "packages/grafana-alerting/LICENSE_APACHE2": "Apache-2.0",
    "packages/grafana-api-clients/LICENSE_APACHE2": "Apache-2.0",
    "packages/grafana-data/LICENSE_APACHE2": "Apache-2.0",
    "packages/grafana-e2e-selectors/LICENSE_APACHE2": "Apache-2.0",
    "packages/grafana-eslint-rules/LICENSE_APACHE2": "Apache-2.0",
    "packages/grafana-flamegraph/LICENSE_APACHE2": "Apache-2.0",
    "packages/grafana-i18n/LICENSE_APACHE2": "Apache-2.0",
    "packages/grafana-o11y-ds-frontend/LICENSE_AGPL": "AGPL-3.0-only",
    "packages/grafana-openapi/LICENSE_APACHE2": "Apache-2.0",
    "packages/grafana-runtime/LICENSE_APACHE2": "Apache-2.0",
    "packages/grafana-schema/LICENSE_APACHE2": "Apache-2.0",
    "packages/grafana-sql/LICENSE_AGPL": "AGPL-3.0-only",
    "packages/grafana-test-utils/LICENSE_APACHE2": "Apache-2.0",
    "packages/grafana-ui/LICENSE_APACHE2": "Apache-2.0",
    "packages/mapbox-jsonlint-lines-primitives/LICENSE": "MIT",
    "packaging/msi/resources/LICENSE.md": "AGPL-3.0-only",
    "packaging/msi/resources/LICENSE.rtf": "AGPL-3.0-only",
    "pkg/build/wire/LICENSE": "Apache-2.0",
    "pkg/components/loki/logproto/LICENSE_APACHE2": "Apache-2.0",
    "pkg/services/live/pipeline/tree/LICENSE": "BSD-3-Clause",
    "pkg/util/xorm/LICENSE": "BSD-3-Clause",
    "public/app/features/explore/TraceView/components/LICENSE_APACHE2": "Apache-2.0",
    "public/img/icons/solid/LICENSE_APACHE2": "Apache-2.0",
    "public/img/icons/unicons/LICENSE_APACHE2": "Apache-2.0",
}
EXPECTED_NOTICE_PATHS = {
    "NOTICE.md",
    "packages/mapbox-jsonlint-lines-primitives/NOTICE.md",
    "public/img/icons/solid/NOTICE.txt",
    "public/img/icons/unicons/NOTICE.txt",
}
EXPECTED_ASSET_PATHS = set(EXPECTED_ASSET_EXPRESSIONS) | EXPECTED_NOTICE_PATHS


class ProvenanceError(ValueError):
    """The manifest cannot prove its declared source contract."""


def load_manifest(path: Path) -> dict[str, Any]:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise ProvenanceError(f"cannot read Grafana provenance manifest: {error}") from error
    if not isinstance(value, dict) or not all(isinstance(key, str) for key in value):
        raise ProvenanceError("Grafana provenance manifest must be an object with string keys")
    return value


def _mapping(value: object, label: str, failures: list[str]) -> dict[str, Any]:
    if not isinstance(value, dict) or not all(isinstance(key, str) for key in value):
        failures.append(f"{label} must be an object with string keys")
        return {}
    return value


def _exact_keys(value: dict[str, Any], expected: set[str], label: str, failures: list[str]) -> None:
    actual = set(value)
    if actual != expected:
        failures.append(
            f"{label} fields differ: missing={sorted(expected - actual)}, "
            f"unexpected={sorted(actual - expected)}"
        )


def _text(value: object, label: str, failures: list[str]) -> str:
    if not isinstance(value, str) or not value.strip() or value != value.strip():
        failures.append(f"{label} must be non-empty trimmed text")
        return ""
    return value


def _sha(value: object, label: str, failures: list[str]) -> str:
    text = _text(value, label, failures)
    if text and SHA256.fullmatch(text) is None:
        failures.append(f"{label} must be a lowercase SHA-256")
    return text


def _positive_int(value: object, label: str, failures: list[str]) -> int:
    if type(value) is not int or value <= 0:
        failures.append(f"{label} must be a positive integer")
        return 0
    return value


def _relative(value: object, label: str, failures: list[str]) -> str:
    text = _text(value, label, failures)
    path = PurePosixPath(text)
    if text and (path.is_absolute() or any(part in {"", ".", ".."} for part in path.parts)):
        failures.append(f"{label} must be a traversal-free relative path")
    return text


def _hash_file(root: Path, relative: str, label: str, failures: list[str]) -> str:
    path = root / relative
    try:
        mode = path.stat(follow_symlinks=False).st_mode
        if not stat.S_ISREG(mode):
            raise OSError("not a regular file")
        return hashlib.sha256(path.read_bytes()).hexdigest()
    except OSError as error:
        failures.append(f"{label} is unreadable: {error}")
        return ""


def _load_versions(root: Path, failures: list[str]) -> dict[str, Any]:
    try:
        with (root / LOCK_PATH).open("rb") as handle:
            value = tomllib.load(handle)
    except (OSError, tomllib.TOMLDecodeError) as error:
        failures.append(f"versions.lock is unreadable: {error}")
        return {}
    return value


def _validate_source(source: dict[str, Any], versions: dict[str, Any], failures: list[str]) -> None:
    _exact_keys(
        source,
        {
            "repository",
            "version",
            "revision",
            "source_tree",
            "release_tag",
            "release_tag_object",
            "archive_url",
            "archive_sha256",
            "archive_members",
            "archive_regular_bytes",
            "archive_symlinks",
            "builder_images",
            "files",
            "go_graph",
            "yarn_graph",
            "discovered_license_notice_assets",
        },
        "source",
        failures,
    )
    revision = _text(source.get("revision"), "source.revision", failures)
    version = _text(source.get("version"), "source.version", failures)
    if revision and GIT_COMMIT.fullmatch(revision) is None:
        failures.append("source.revision must be an immutable Git commit")
    repository = _text(source.get("repository"), "source.repository", failures)
    if repository and repository != "https://github.com/grafana/grafana":
        failures.append("source.repository must be the reviewed Grafana repository")
    if version and version != "13.1.4":
        failures.append("source.version must equal the reviewed Grafana 13.1.4 release")
    source_tree = _text(source.get("source_tree"), "source.source_tree", failures)
    if source_tree and GIT_COMMIT.fullmatch(source_tree) is None:
        failures.append("source.source_tree must be an immutable Git tree hash")
    release_tag = _text(source.get("release_tag"), "source.release_tag", failures)
    if release_tag and release_tag != "v13.1.4":
        failures.append("source.release_tag must equal v13.1.4")
    release_tag_object = _text(
        source.get("release_tag_object"), "source.release_tag_object", failures
    )
    if release_tag_object and GIT_COMMIT.fullmatch(release_tag_object) is None:
        failures.append("source.release_tag_object must be an immutable Git object")
    archive_url = _text(source.get("archive_url"), "source.archive_url", failures)
    if (
        archive_url
        and archive_url != f"https://codeload.github.com/grafana/grafana/tar.gz/{revision}"
    ):
        failures.append("source.archive_url must be the HTTPS codeload URL for source.revision")
    _sha(source.get("archive_sha256"), "source.archive_sha256", failures)
    archive_members = _positive_int(
        source.get("archive_members"), "source.archive_members", failures
    )
    archive_regular_bytes = _positive_int(
        source.get("archive_regular_bytes"), "source.archive_regular_bytes", failures
    )
    if archive_members > MAX_ARCHIVE_MEMBERS:
        failures.append(
            f"source.archive_members exceeds the {MAX_ARCHIVE_MEMBERS}-member safety bound"
        )
    if archive_regular_bytes > MAX_ARCHIVE_REGULAR_BYTES:
        failures.append(
            f"source.archive_regular_bytes exceeds the {MAX_ARCHIVE_REGULAR_BYTES}-byte safety bound"
        )
    if type(source.get("archive_symlinks")) is not int or source["archive_symlinks"] < 0:
        failures.append("source.archive_symlinks must be a non-negative integer")

    containers = _mapping(versions.get("containers"), "versions.lock.containers", failures)
    lock_grafana = _mapping(versions.get("grafana"), "versions.lock.grafana", failures)
    builders = _mapping(source.get("builder_images"), "source.builder_images", failures)
    _exact_keys(builders, {"go", "node", "runtime"}, "source.builder_images", failures)
    expected_builders = {
        "go": "go_1_26_7_alpine_3_24",
        "node": "node_24_19_0_alpine_3_23",
        "runtime": "alpine_3_23_5",
    }
    for name, lock_name in expected_builders.items():
        value = _text(builders.get(name), f"source.builder_images.{name}", failures)
        if value and DIGEST.fullmatch(value) is None:
            failures.append(
                f"source.builder_images.{name} must be a digest-pinned Docker reference"
            )
        expected = (
            containers.get(lock_name, {}).get("reference")
            if isinstance(containers.get(lock_name), dict)
            else None
        )
        if expected != value:
            failures.append(f"source.builder_images.{name} differs from versions.lock {lock_name}")

    lock_to_source = {
        "version": "version",
        "source_revision": "revision",
        "source_tree": "source_tree",
        "release_tag": "release_tag",
        "release_tag_object": "release_tag_object",
        "source_archive_url": "archive_url",
        "source_archive_sha256": "archive_sha256",
        "source_archive_members": "archive_members",
        "source_archive_regular_bytes": "archive_regular_bytes",
        "source_archive_symlinks": "archive_symlinks",
    }
    for lock_key, source_key in lock_to_source.items():
        if lock_grafana.get(lock_key) != source.get(source_key):
            failures.append(f"source.{source_key} differs from versions.lock grafana.{lock_key}")

    files = _mapping(source.get("files"), "source.files", failures)
    expected_file_keys = set(SOURCE_FILE_PATHS) | {"patched_webpack_config_sha256"}
    _exact_keys(files, expected_file_keys, "source.files", failures)
    for field, relative in SOURCE_FILE_PATHS.items():
        digest = _sha(files.get(field), f"source.files.{field}", failures)
        lock_field = LOCK_FILE_FIELDS[field]
        if lock_grafana.get(lock_field) != digest:
            failures.append(f"source.files.{field} differs from versions.lock grafana.{lock_field}")
        if relative == "scripts/webpack/webpack.prod.ts":
            continue
    patched = _sha(
        files.get("patched_webpack_config_sha256"),
        "source.files.patched_webpack_config_sha256",
        failures,
    )
    if lock_grafana.get("patched_webpack_config_sha256") != patched:
        failures.append("source.files.patched_webpack_config_sha256 differs from versions.lock")

    go_graph = _mapping(source.get("go_graph"), "source.go_graph", failures)
    _exact_keys(
        go_graph,
        {"mode", "resolved_module_count", "workspace_module_count", "edge_count", "sha256"},
        "source.go_graph",
        failures,
    )
    if go_graph.get("mode") != "workspace":
        failures.append("source.go_graph.mode must explicitly select the go.work workspace")
    for field in ("resolved_module_count", "workspace_module_count", "edge_count"):
        _positive_int(go_graph.get(field), f"source.go_graph.{field}", failures)
    graph_sha = _sha(go_graph.get("sha256"), "source.go_graph.sha256", failures)
    for field in (
        "source_go_graph_sha256",
        "source_go_graph_module_count",
        "source_go_workspace_module_count",
        "source_go_graph_edge_count",
    ):
        lock_value = lock_grafana.get(field)
        expected = {
            "source_go_graph_sha256": graph_sha,
            "source_go_graph_module_count": go_graph.get("resolved_module_count"),
            "source_go_workspace_module_count": go_graph.get("workspace_module_count"),
            "source_go_graph_edge_count": go_graph.get("edge_count"),
        }[field]
        if lock_value != expected:
            failures.append(f"source.go_graph differs from versions.lock grafana.{field}")

    yarn_graph = _mapping(source.get("yarn_graph"), "source.yarn_graph", failures)
    _exact_keys(yarn_graph, {"descriptor_count", "checksum_count"}, "source.yarn_graph", failures)
    descriptor_count = _positive_int(
        yarn_graph.get("descriptor_count"), "source.yarn_graph.descriptor_count", failures
    )
    checksum_count = _positive_int(
        yarn_graph.get("checksum_count"), "source.yarn_graph.checksum_count", failures
    )
    if lock_grafana.get("source_yarn_descriptor_count") != descriptor_count:
        failures.append("source.yarn_graph.descriptor_count differs from versions.lock")
    if lock_grafana.get("source_yarn_checksum_count") != checksum_count:
        failures.append("source.yarn_graph.checksum_count differs from versions.lock")

    assets = source.get("discovered_license_notice_assets")
    if not isinstance(assets, list):
        failures.append("source.discovered_license_notice_assets must be an array")
        assets = []
    observed_paths: list[str] = []
    for index, raw in enumerate(assets):
        item = _mapping(raw, f"source.license/notice asset[{index}]", failures)
        kind = item.get("kind")
        expected_keys = (
            {"path", "sha256", "kind", "spdx_expression"}
            if kind == "license"
            else {"path", "sha256", "kind"}
        )
        _exact_keys(item, expected_keys, f"source.license/notice asset[{index}]", failures)
        path = _relative(item.get("path"), f"source.license/notice asset[{index}].path", failures)
        digest = _sha(item.get("sha256"), f"source.license/notice asset[{index}].sha256", failures)
        if kind not in {"license", "notice"}:
            failures.append(f"source.license/notice asset[{index}].kind is unsupported")
        if path:
            observed_paths.append(path)
            if path in EXPECTED_ASSET_EXPRESSIONS:
                if item.get("spdx_expression") != EXPECTED_ASSET_EXPRESSIONS[path]:
                    failures.append(
                        f"source.license/notice asset {path} has the wrong SPDX review expression"
                    )
            elif path in EXPECTED_NOTICE_PATHS:
                if kind != "notice":
                    failures.append(f"source.license/notice asset {path} must be a notice")
            else:
                failures.append(
                    f"source.license/notice asset {path} is not in the reviewed discovery set"
                )
        if digest and path and path in SOURCE_FILE_PATHS.values():
            expected = files.get(
                next(field for field, value in SOURCE_FILE_PATHS.items() if value == path)
            )
            if digest != expected:
                failures.append(
                    f"source.license/notice asset {path} differs from the source file hash"
                )
    if observed_paths != sorted(set(observed_paths)):
        failures.append("source.license/notice assets must be sorted and unique")
    if set(observed_paths) != EXPECTED_ASSET_PATHS:
        failures.append(
            "source.license/notice asset discovery differs from the reviewed legal-file set: "
            f"missing={sorted(EXPECTED_ASSET_PATHS - set(observed_paths))}, "
            f"extra={sorted(set(observed_paths) - EXPECTED_ASSET_PATHS)}"
        )


def _validate_dockerfile(
    root: Path,
    source: dict[str, Any],
    versions: dict[str, Any],
    failures: list[str],
) -> None:
    path = root / DOCKERFILE_PATH
    try:
        dockerfile = path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as error:
        failures.append(f"Grafana Dockerfile is unreadable: {error}")
        return
    lock_grafana = versions.get("grafana", {})
    if not isinstance(lock_grafana, dict):
        failures.append("versions.lock.grafana must be an object for Dockerfile receipt validation")
    else:
        failures.extend(
            dockerfile_instruction_failures(
                dockerfile, lock_grafana.get("dockerfile_instructions_sha256")
            )
        )
    files = source.get("files", {})
    if not isinstance(files, dict):
        files = {}
    go_graph = source.get("go_graph", {})
    if not isinstance(go_graph, dict):
        go_graph = {}
    yarn_graph = source.get("yarn_graph", {})
    if not isinstance(yarn_graph, dict):
        yarn_graph = {}
    fragments = [
        f"wget -O /tmp/grafana.tar.gz '{source.get('archive_url')}'",
        f"echo '{source.get('archive_sha256')}  /tmp/grafana.tar.gz' | sha256sum -c -",
        f"NR != {source.get('archive_members')}",
        f"regular_bytes != {source.get('archive_regular_bytes')}",
        "symlinks++",
        "GOTOOLCHAIN=local go mod verify",
        "go mod graph",
        "LC_ALL=C sort | sha256sum",
        str(go_graph.get("sha256")),
        str(go_graph.get("edge_count")),
        "go.work",
        "go.work.sum",
        "yarn.lock",
        str(yarn_graph.get("descriptor_count")),
        str(yarn_graph.get("checksum_count")),
        "node .yarn/releases/yarn-4.15.0.cjs install --immutable",
        'org.opencontainers.image.licenses="NOASSERTION"',
        "USER 472:0",
    ]
    for fragment in fragments:
        if fragment not in dockerfile:
            failures.append(f"Grafana Dockerfile lacks provenance fragment {fragment!r}")
    for field, relative in SOURCE_FILE_PATHS.items():
        digest = files.get(field)
        if isinstance(digest, str) and f"{digest}  {relative}" not in dockerfile:
            failures.append(f"Grafana Dockerfile does not bind {field} for {relative}")
    patched = files.get("patched_webpack_config_sha256")
    if isinstance(patched, str) and f"{patched}  scripts/webpack/webpack.prod.ts" not in dockerfile:
        failures.append("Grafana Dockerfile does not bind the patched webpack source hash")
    if re.search(r"(?im)^\s*#\s*(?:syntax|escape)\s*=", dockerfile):
        failures.append("Grafana Dockerfile parser directives are forbidden")
    if re.search(r"(?im)^\s*ARG\s+", dockerfile):
        failures.append("Grafana Dockerfile must not expose caller-overridable build arguments")


def _validate_license_decision(root: Path, decision: dict[str, Any], failures: list[str]) -> None:
    _exact_keys(
        decision,
        {
            "policy_path",
            "policy_sha256",
            "default_project_license",
            "denied_policy_family",
            "status",
            "reason",
            "legal_approval",
            "publication_clearance",
        },
        "license_decision",
        failures,
    )
    policy_path = _relative(decision.get("policy_path"), "license_decision.policy_path", failures)
    policy_sha = _sha(decision.get("policy_sha256"), "license_decision.policy_sha256", failures)
    if policy_path:
        actual = _hash_file(root, policy_path, "license policy", failures)
        if actual and actual != policy_sha:
            failures.append("license_decision policy checksum differs from the repository policy")
    if decision.get("default_project_license") != "AGPL-3.0-only":
        failures.append("license_decision must retain Grafana's AGPL-3.0-only source license")
    if decision.get("denied_policy_family") != "AGPL-":
        failures.append("license_decision must bind the active AGPL- policy family")
    if decision.get("status") != "PENDING_HUMAN_OR_RFC":
        failures.append(
            "license_decision approved status cannot be changed by metadata alone; a reviewed human/RFC "
            "decision contract is required"
        )
    for field in ("legal_approval", "publication_clearance"):
        if decision.get(field) != "not_claimed":
            failures.append(f"license_decision.{field} must remain not_claimed")
    _text(decision.get("reason"), "license_decision.reason", failures)


def _validate_closure(closure: dict[str, Any], failures: list[str]) -> None:
    _exact_keys(closure, {"go", "node_yarn", "final_image_notices"}, "closure", failures)
    go = _mapping(closure.get("go"), "closure.go", failures)
    _exact_keys(
        go,
        {
            "source_checksums",
            "workspace_and_graph",
            "transitive_license_inventory",
            "transitive_notice_bundle",
        },
        "closure.go",
        failures,
    )
    if go.get("source_checksums") != "bound" or go.get("workspace_and_graph") != "bound":
        failures.append("closure.go must keep source checksums and workspace graph bound")
    if (
        go.get("transitive_license_inventory") != "pending"
        or go.get("transitive_notice_bundle") != "pending"
    ):
        failures.append("closure.go cannot claim transitive license or notice closure")
    node = _mapping(closure.get("node_yarn"), "closure.node_yarn", failures)
    _exact_keys(
        node,
        {
            "lock_and_artifact_checksums",
            "package_source_provenance",
            "transitive_license_inventory",
            "transitive_notice_bundle",
        },
        "closure.node_yarn",
        failures,
    )
    if node.get("lock_and_artifact_checksums") != "bound":
        failures.append("closure.node_yarn must retain immutable lock/artifact checksums")
    for field in (
        "package_source_provenance",
        "transitive_license_inventory",
        "transitive_notice_bundle",
    ):
        if node.get(field) != "pending":
            failures.append(f"closure.node_yarn.{field} cannot claim an unimplemented closure")
    final_notices = _mapping(
        closure.get("final_image_notices"), "closure.final_image_notices", failures
    )
    _exact_keys(final_notices, {"status", "copied_paths"}, "closure.final_image_notices", failures)
    if final_notices.get("status") != "root_notices_only":
        failures.append("closure.final_image_notices must state that only root notices are copied")
    copied = final_notices.get("copied_paths")
    if copied != [
        "/usr/share/licenses/grafana/LICENSE",
        "/usr/share/licenses/grafana/LICENSING.md",
        "/usr/share/licenses/grafana/NOTICE.md",
    ]:
        failures.append("closure.final_image_notices copied_paths differ from the Dockerfile")


def _validate_minio_decision(decision: dict[str, Any], failures: list[str]) -> None:
    _exact_keys(
        decision,
        {"status", "selected_option", "options", "required_evidence"},
        "minio_decision",
        failures,
    )
    if decision.get("status") != "PENDING_HUMAN_OR_RFC":
        failures.append("minio_decision cannot choose a service or risk exception in this slice")
    if decision.get("selected_option") is not None:
        failures.append("minio_decision.selected_option must remain null")
    if decision.get("options") != [
        "local_only_time_bounded_risk_acceptance",
        "rfc_backed_maintained_s3_replacement",
        "repository_patched_source_build",
    ]:
        failures.append("minio_decision options must retain all three explicit choices")
    if not isinstance(decision.get("required_evidence"), list) or not decision["required_evidence"]:
        failures.append("minio_decision.required_evidence must remain non-empty")


def validate_manifest(root: Path, manifest: dict[str, Any]) -> list[str]:
    failures: list[str] = []
    _exact_keys(
        manifest,
        {
            "schema_version",
            "task_id",
            "artifact",
            "status",
            "source",
            "license_decision",
            "closure",
            "minio_decision",
        },
        "manifest",
        failures,
    )
    if type(manifest.get("schema_version")) is not int or manifest.get("schema_version") != 1:
        failures.append("manifest.schema_version must equal integer 1")
    if manifest.get("task_id") != "M0-011":
        failures.append("manifest.task_id must equal M0-011")
    _text(manifest.get("artifact"), "manifest.artifact", failures)
    if manifest.get("status") != "SOURCE_BOUND_LOCAL_ONLY":
        failures.append("manifest.status must remain SOURCE_BOUND_LOCAL_ONLY")
    versions = _load_versions(root, failures)
    _validate_source(_mapping(manifest.get("source"), "source", failures), versions, failures)
    _validate_dockerfile(
        root,
        _mapping(manifest.get("source"), "source", failures),
        versions,
        failures,
    )
    _validate_license_decision(
        root, _mapping(manifest.get("license_decision"), "license_decision", failures), failures
    )
    _validate_closure(_mapping(manifest.get("closure"), "closure", failures), failures)
    _validate_minio_decision(
        _mapping(manifest.get("minio_decision"), "minio_decision", failures), failures
    )
    return failures


def _safe_archive_member(
    member: tarfile.TarInfo, root_name: str, seen: set[str], failures: list[str]
) -> str:
    raw_name = member.name.rstrip("/")
    path = PurePosixPath(raw_name)
    if not raw_name or path.is_absolute() or any(part in {"", ".", ".."} for part in path.parts):
        failures.append(f"source archive contains unsafe path {member.name!r}")
        return ""
    try:
        relative = path.relative_to(PurePosixPath(root_name))
    except ValueError:
        failures.append(f"source archive member escapes its revision root: {member.name!r}")
        return ""
    relative_text = relative.as_posix()
    if relative_text in seen:
        failures.append(f"source archive contains duplicate member {member.name!r}")
    seen.add(relative_text)
    if member.issym() or member.islnk():
        target = PurePosixPath(member.linkname)
        resolved_parts = list(path.parent.parts)
        unsafe_target = target.is_absolute()
        for part in target.parts:
            if part in {"", "."}:
                continue
            if part == "..":
                if len(resolved_parts) <= 1 or resolved_parts[-1] == root_name:
                    unsafe_target = True
                    break
                resolved_parts.pop()
                continue
            resolved_parts.append(part)
        if unsafe_target or not resolved_parts or resolved_parts[0] != root_name:
            failures.append(f"source archive link escapes its member root: {member.name!r}")
    elif not (member.isdir() or member.isfile()):
        failures.append(f"source archive contains unsupported member type: {member.name!r}")
    return relative_text


def discover_license_notice_paths(members: list[tarfile.TarInfo], root_name: str) -> set[str]:
    """Enumerate every regular archive member with an upstream legal-file name."""

    discovered: set[str] = set()
    root = PurePosixPath(root_name)
    for member in members:
        if not member.isfile():
            continue
        path = PurePosixPath(member.name.rstrip("/"))
        try:
            relative = path.relative_to(root).as_posix()
        except ValueError:
            continue
        if LEGAL_ASSET_BASENAME.match(PurePosixPath(relative).name):
            discovered.add(relative)
    return discovered


def compute_yarn_graph(lock_text: str) -> dict[str, int]:
    """Recompute the descriptor/checksum evidence from the authenticated lock text."""

    lines = [line.rstrip("\r") for line in lock_text.splitlines()]
    return {
        "descriptor_count": sum(
            1 for line in lines if line and not line.startswith((" ", "#")) and line.endswith(":")
        ),
        "checksum_count": sum(1 for line in lines if line.startswith("  checksum: ")),
    }


def _json_stream(stdout: str) -> list[dict[str, Any]]:
    decoder = json.JSONDecoder()
    records: list[dict[str, Any]] = []
    offset = 0
    while offset < len(stdout):
        while offset < len(stdout) and stdout[offset].isspace():
            offset += 1
        if offset >= len(stdout):
            break
        try:
            value, offset = decoder.raw_decode(stdout, offset)
        except json.JSONDecodeError as error:
            raise ProvenanceError("Grafana Go module replay returned invalid JSON") from error
        if not isinstance(value, dict):
            raise ProvenanceError("Grafana Go module replay returned a non-object module record")
        records.append(value)
    return records


def _workspace_module_count(go_work_text: str) -> int:
    count = 0
    in_use_block = False
    for raw_line in go_work_text.splitlines():
        line = raw_line.split("//", 1)[0].strip()
        if not line:
            continue
        if line == "use (":
            in_use_block = True
            continue
        if in_use_block:
            if line == ")":
                in_use_block = False
            else:
                count += 1
            continue
        if line.startswith("use "):
            count += 1
    return count


def compute_go_graph(
    source_root: Path,
    module_cache: Path,
    builder_image: str,
    expected_go_version: str | None = None,
) -> dict[str, int | str]:
    """Recompute the workspace module graph from authenticated Go metadata."""

    runner_source = {
        "builder_image": builder_image,
        "proxy": "https://proxy.golang.org",
        "sumdb": "sum.golang.org",
    }
    try:
        validate_local_docker()
        ensure_builder_image(runner_source)
    except GoReplayError as error:
        raise ProvenanceError(f"Grafana Go replay environment is unavailable: {error}") from error
    context = GoReplayContext(
        runner="docker",
        source_root=source_root,
        module_cache=module_cache,
        source=runner_source,
    )
    workspace_environment = {"GOWORK": "/source/go.work"}
    try:
        version_output = run_go(
            ["version"],
            context=context,
            extra_environment=workspace_environment,
        )
    except GoReplayError as error:
        raise ProvenanceError(f"Grafana Go version probe failed: {error}") from error
    if expected_go_version:
        expected = f"go{expected_go_version}"
        if not re.search(rf"\b{re.escape(expected)}\b", version_output):
            raise ProvenanceError(
                f"Grafana Go replay requires {expected}, got {version_output.strip()!r}"
            )
    try:
        run_go(
            ["mod", "download"],
            context=context,
            network=True,
            extra_environment=workspace_environment,
        )
        run_go(
            ["mod", "verify"],
            context=context,
            extra_environment=workspace_environment,
        )
        network_graph_output = run_go(
            ["mod", "graph"],
            context=context,
            network=True,
            extra_environment=workspace_environment,
        )
        network_modules_output = run_go(
            ["list", "-m", "-json", "all"],
            context=context,
            network=True,
            extra_environment=workspace_environment,
        )
        graph_output = run_go(
            ["mod", "graph"],
            context=context,
            extra_environment=workspace_environment,
        )
        modules_output = run_go(
            ["list", "-m", "-json", "all"],
            context=context,
            extra_environment=workspace_environment,
        )
    except GoReplayError as error:
        raise ProvenanceError(f"Grafana Go workspace replay failed: {error}") from error
    if (network_graph_output, network_modules_output) != (graph_output, modules_output):
        raise ProvenanceError("Grafana Go online and offline workspace replay results differ")
    graph_lines = [line for line in graph_output.splitlines() if line]
    normalized_graph = "\n".join(sorted(graph_lines)) + "\n"
    records = _json_stream(modules_output)
    go_work = source_root / "go.work"
    try:
        workspace_module_count = _workspace_module_count(go_work.read_text(encoding="utf-8"))
    except (OSError, UnicodeError) as error:
        raise ProvenanceError(f"Grafana Go workspace metadata is unreadable: {error}") from error
    main_module_count = sum(1 for record in records if record.get("Main") is True)
    if not records or main_module_count != workspace_module_count:
        raise ProvenanceError(
            "Grafana Go module replay workspace count differs: "
            f"workspace={workspace_module_count}, main={main_module_count}"
        )
    return {
        "mode": "workspace",
        "resolved_module_count": len(records) - main_module_count,
        "workspace_module_count": workspace_module_count,
        "edge_count": len(graph_lines),
        "sha256": hashlib.sha256(normalized_graph.encode("utf-8")).hexdigest(),
    }


def validate_computed_evidence(source_root: Path, source: dict[str, Any]) -> list[str]:
    """Compare recomputed Go/Yarn evidence with the reviewed source contract."""

    failures: list[str] = []
    builder_images = source.get("builder_images", {})
    expected_go_version: str | None = None
    builder_image: str | None = None
    if isinstance(builder_images, dict):
        builder = builder_images.get("go")
        if isinstance(builder, str):
            builder_image = builder
            match = re.search(r"golang:(\d+\.\d+\.\d+)-", builder)
            if match:
                expected_go_version = match.group(1)
    if builder_image is None:
        return ["authenticated Grafana Go replay requires a digest-pinned builder image"]
    try:
        with tempfile.TemporaryDirectory(
            prefix="engram-grafana-go-cache-", dir=source_root.parent
        ) as directory:
            go_graph = compute_go_graph(
                source_root,
                Path(directory),
                builder_image,
                expected_go_version,
            )
    except (OSError, ProvenanceError) as error:
        return [str(error)]
    expected_go = source.get("go_graph", {})
    if go_graph != expected_go:
        failures.append(
            "authenticated Grafana Go graph differs from the manifest: "
            f"expected={expected_go!r}, actual={go_graph!r}"
        )
    try:
        yarn_text = (source_root / "yarn.lock").read_text(encoding="utf-8")
    except (OSError, UnicodeError) as error:
        failures.append(f"authenticated Grafana Yarn lock is unreadable: {error}")
    else:
        actual_yarn = compute_yarn_graph(yarn_text)
        expected_yarn = source.get("yarn_graph", {})
        if actual_yarn != expected_yarn:
            failures.append(
                "authenticated Grafana Yarn graph differs from the manifest: "
                f"expected={expected_yarn!r}, actual={actual_yarn!r}"
            )
    return failures


def _replay_file(relative: str) -> bool:
    return (
        relative in {"go.mod", "go.sum", "go.work", "go.work.sum", "yarn.lock"}
        or relative.endswith("/go.mod")
        or relative.endswith("/go.sum")
    )


def validate_source_archive(
    root: Path,
    manifest: dict[str, Any],
    archive_path: Path,
    verify_computations: bool = False,
) -> list[str]:
    """Recompute archive and source-file evidence from an official codeload archive."""

    failures = validate_manifest(root, manifest)
    source = manifest.get("source")
    if not isinstance(source, dict):
        return [*failures, "source archive validation requires a valid source mapping"]
    if failures:
        return failures
    archive_sha = source.get("archive_sha256")
    if not isinstance(archive_sha, str):
        return [*failures, "source archive validation requires source.archive_sha256"]
    if not archive_path.is_file():
        return [*failures, f"source archive is not a regular file: {archive_path}"]
    try:
        archive_size = archive_path.stat().st_size
    except OSError as error:
        return [*failures, f"source archive size cannot be inspected: {error}"]
    if archive_size > MAX_ARCHIVE_BYTES:
        return [*failures, f"source archive exceeds the {MAX_ARCHIVE_BYTES}-byte safety bound"]
    actual_sha = hashlib.sha256(archive_path.read_bytes()).hexdigest()
    if actual_sha != archive_sha:
        failures.append("source archive SHA-256 differs from the manifest")
        return failures
    root_name = f"grafana-{source['revision']}"
    seen: set[str] = set()
    regular_bytes = 0
    symlinks = 0
    required: dict[str, bytes] = {}
    replay_files: dict[str, bytes] = {}
    members: list[tarfile.TarInfo] = []
    try:
        with tarfile.open(archive_path, "r:gz") as archive:
            for member in archive:
                if len(members) >= MAX_ARCHIVE_MEMBERS:
                    failures.append(
                        f"source archive exceeds the {MAX_ARCHIVE_MEMBERS}-member safety bound"
                    )
                    return failures
                members.append(member)
            for member in members:
                relative = _safe_archive_member(member, root_name, seen, failures)
                if member.issym() or member.islnk():
                    symlinks += 1
                    continue
                if member.isfile():
                    regular_bytes += member.size
                    if member.size < 0:
                        failures.append(f"source archive member has a negative size: {member.name}")
                        continue
                    if regular_bytes > MAX_ARCHIVE_REGULAR_BYTES:
                        failures.append(
                            f"source archive exceeds the {MAX_ARCHIVE_REGULAR_BYTES}-byte regular-file safety bound"
                        )
                        return failures
                    if (
                        relative in set(SOURCE_FILE_PATHS.values())
                        or LEGAL_ASSET_BASENAME.match(PurePosixPath(relative).name)
                        or _replay_file(relative)
                    ):
                        handle = archive.extractfile(member)
                        if handle is None:
                            failures.append(f"source archive member cannot be read: {member.name}")
                        elif member.size > MAX_REQUIRED_FILE_BYTES:
                            failures.append(
                                f"required source archive member exceeds the {MAX_REQUIRED_FILE_BYTES}-byte safety bound: {member.name}"
                            )
                        else:
                            content = handle.read()
                            required[relative] = content
                            if _replay_file(relative):
                                replay_files[relative] = content
    except (OSError, tarfile.TarError) as error:
        failures.append(f"source archive cannot be inspected: {error}")
        return failures
    if len(members) != source["archive_members"]:
        failures.append("source archive member count differs from the manifest")
    if regular_bytes != source["archive_regular_bytes"]:
        failures.append("source archive regular-file byte count differs from the manifest")
    if symlinks != source["archive_symlinks"]:
        failures.append("source archive symlink count differs from the manifest")
    discovered_paths = discover_license_notice_paths(members, root_name)
    declared_paths = {
        asset.get("path")
        for asset in source["discovered_license_notice_assets"]
        if isinstance(asset, dict)
    }
    if discovered_paths != declared_paths:
        failures.append(
            "source archive license/notice discovery differs from the manifest: "
            f"missing={sorted(declared_paths - discovered_paths)}, "
            f"extra={sorted(discovered_paths - declared_paths)}"
        )
    files = source["files"]
    for field, relative in SOURCE_FILE_PATHS.items():
        content = required.get(relative)
        if content is None:
            failures.append(f"source archive is missing required file {relative}")
        elif hashlib.sha256(content).hexdigest() != files[field]:
            failures.append(f"source archive file hash differs for {relative}")
    for asset in source["discovered_license_notice_assets"]:
        relative = asset["path"]
        content = required.get(relative)
        if content is None:
            failures.append(f"source archive is missing discovered license/notice {relative}")
        elif hashlib.sha256(content).hexdigest() != asset["sha256"]:
            failures.append(f"source archive license/notice hash differs for {relative}")
    if verify_computations:
        with tempfile.TemporaryDirectory(prefix="engram-grafana-go-replay-") as directory:
            replay_root = Path(directory)
            for relative, content in replay_files.items():
                path = replay_root / relative
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(content)
            failures.extend(validate_computed_evidence(replay_root, source))
    return failures


def release_admission_failures(manifest: dict[str, Any]) -> list[str]:
    """Return blockers for publication/release use without choosing them here."""

    failures: list[str] = []
    license_decision = manifest.get("license_decision", {})
    license_status = license_decision.get("status") if isinstance(license_decision, dict) else None
    if license_status != "APPROVED_BY_HUMAN_OR_RFC":
        failures.append(
            "Grafana release admission is blocked: AGPL license decision is not approved"
        )
    closure = manifest.get("closure", {})
    go = closure.get("go", {}) if isinstance(closure, dict) else {}
    node = closure.get("node_yarn", {}) if isinstance(closure, dict) else {}
    if not isinstance(go, dict):
        go = {}
    if not isinstance(node, dict):
        node = {}
    if (
        go.get("transitive_license_inventory") != "complete"
        or go.get("transitive_notice_bundle") != "complete"
    ):
        failures.append(
            "Grafana release admission is blocked: Go license/notice closure is incomplete"
        )
    if (
        node.get("package_source_provenance") != "complete"
        or node.get("transitive_license_inventory") != "complete"
        or node.get("transitive_notice_bundle") != "complete"
    ):
        failures.append(
            "Grafana release admission is blocked: Node/Yarn provenance/license/notice closure is incomplete"
        )
    final_image_notices = (
        closure.get("final_image_notices", {}) if isinstance(closure, dict) else {}
    )
    if not isinstance(final_image_notices, dict) or final_image_notices.get("status") != "complete":
        failures.append(
            "Grafana release admission is blocked: final-image notice bundle is incomplete"
        )
    minio = manifest.get("minio_decision", {})
    if (
        not isinstance(minio, dict)
        or minio.get("status") != "APPROVED_BY_HUMAN_OR_RFC"
        or not minio.get("selected_option")
    ):
        failures.append("M0-011 release admission is blocked: MinIO decision is still pending")
    return failures


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--manifest", type=Path, default=ROOT / MANIFEST_PATH)
    parser.add_argument("--source-archive", type=Path)
    parser.add_argument(
        "--verify-computations",
        action="store_true",
        help="recompute Go workspace and Yarn lock evidence from the source archive",
    )
    parser.add_argument("--require-release-ready", action="store_true")
    arguments = parser.parse_args()
    try:
        if arguments.verify_computations and not arguments.source_archive:
            raise ProvenanceError("--verify-computations requires --source-archive")
        manifest = load_manifest(arguments.manifest)
        failures = (
            validate_source_archive(
                ROOT,
                manifest,
                arguments.source_archive,
                verify_computations=arguments.verify_computations,
            )
            if arguments.source_archive
            else validate_manifest(ROOT, manifest)
        )
        if arguments.require_release_ready:
            failures.extend(release_admission_failures(manifest))
    except ProvenanceError as error:
        print(f"Grafana provenance gate failed closed: {error}")
        return 1
    if failures:
        for failure in failures:
            print(f"FAIL: {failure}")
        return 1
    print(
        "Grafana source-provenance contract passed; release admission remains a separate decision gate."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
