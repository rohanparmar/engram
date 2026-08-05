#!/usr/bin/env python3
"""Validate the split Trivy vulnerability, secret, configuration, and SBOM receipts."""

from __future__ import annotations

import argparse
from datetime import datetime
import json
from pathlib import Path
import re
import sys
import tomllib


ROOT = Path(__file__).resolve().parents[1]
SHA256_ID = re.compile(r"sha256:[0-9a-f]{64}")
REPORT_ID = re.compile(r"[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}")
RFC3339_TIME = re.compile(
    r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}"
    r"(?:[.][0-9]{1,9})?(?:Z|[+-][0-9]{2}:[0-9]{2})"
)
CONTAINER_PURL = re.compile(r"pkg:oci/[^@?#]+@sha256:([0-9a-f]{64})(?:[?][^#]+)?(?:#.*)?")


def load_json(path: Path) -> object:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise ValueError(f"cannot read {path}: {error}") from error


def findings(payload: dict, *, label: str) -> tuple[list[dict], list[dict]]:
    vulnerabilities: list[dict] = []
    secrets: list[dict] = []
    for result_index, result in enumerate(payload["Results"]):
        if not isinstance(result, dict):
            raise ValueError(f"{label} result {result_index} is not an object")
        for key, destination in (
            ("Vulnerabilities", vulnerabilities),
            ("Secrets", secrets),
        ):
            if key not in result:
                continue
            items = result[key]
            if not isinstance(items, list):
                raise ValueError(f"{label} result {result_index} {key} is not a list")
            for finding_index, item in enumerate(items):
                if not isinstance(item, dict):
                    raise ValueError(
                        f"{label} result {result_index} {key} finding "
                        f"{finding_index} is not an object"
                    )
                destination.append(item)
    return vulnerabilities, secrets


def validate_created_at(value: object, *, label: str) -> None:
    if not isinstance(value, str) or RFC3339_TIME.fullmatch(value) is None:
        raise ValueError(f"{label} report has an invalid RFC3339 creation time")
    try:
        parsed = datetime.fromisoformat(
            value.removesuffix("Z") + ("+00:00" if value.endswith("Z") else "")
        )
    except ValueError as error:
        raise ValueError(f"{label} report has an invalid RFC3339 creation time") from error
    if parsed.tzinfo is None or parsed.utcoffset() is None:
        raise ValueError(f"{label} report has an invalid RFC3339 creation time")


def complete_image_metadata(payload: dict, *, label: str) -> dict:
    metadata = payload.get("Metadata")
    if not isinstance(metadata, dict):
        raise ValueError(f"{label} empty report has no complete image metadata")
    image_id = metadata.get("ImageID")
    size = metadata.get("Size")
    image_config = metadata.get("ImageConfig")
    layers = metadata.get("Layers")
    diff_ids = metadata.get("DiffIDs")
    if not isinstance(image_id, str) or SHA256_ID.fullmatch(image_id) is None:
        raise ValueError(f"{label} empty report has no immutable metadata image ID")
    if isinstance(size, bool) or not isinstance(size, int) or size <= 0:
        raise ValueError(f"{label} empty report has no positive image size")
    if not isinstance(image_config, dict):
        raise ValueError(f"{label} empty report has no complete image config")
    if not isinstance(image_config.get("architecture"), str) or not image_config["architecture"]:
        raise ValueError(f"{label} empty report has a malformed image architecture")
    if not isinstance(image_config.get("os"), str) or not image_config["os"]:
        raise ValueError(f"{label} empty report has a malformed image operating system")
    if not isinstance(image_config.get("config"), dict):
        raise ValueError(f"{label} empty report has a malformed runtime image config")
    rootfs = image_config.get("rootfs")
    if not isinstance(rootfs, dict) or rootfs.get("type") != "layers":
        raise ValueError(f"{label} empty report has a malformed image root filesystem")
    rootfs_diff_ids = rootfs.get("diff_ids")
    if (
        not isinstance(diff_ids, list)
        or not diff_ids
        or any(
            not isinstance(value, str) or SHA256_ID.fullmatch(value) is None for value in diff_ids
        )
        or rootfs_diff_ids != diff_ids
    ):
        raise ValueError(f"{label} empty report has malformed immutable layer diff IDs")
    if not isinstance(layers, list) or not layers:
        raise ValueError(f"{label} empty report has no immutable image layers")
    layer_diff_ids: list[str] = []
    for index, layer in enumerate(layers):
        if not isinstance(layer, dict):
            raise ValueError(f"{label} empty report layer {index} is not an object")
        digest = layer.get("Digest")
        diff_id = layer.get("DiffID")
        layer_size = layer.get("Size")
        if not isinstance(digest, str) or SHA256_ID.fullmatch(digest) is None:
            raise ValueError(f"{label} empty report layer {index} has no immutable digest")
        if not isinstance(diff_id, str) or SHA256_ID.fullmatch(diff_id) is None:
            raise ValueError(f"{label} empty report layer {index} has no immutable diff ID")
        if isinstance(layer_size, bool) or not isinstance(layer_size, int) or layer_size < 0:
            raise ValueError(f"{label} empty report layer {index} has an invalid size")
        layer_diff_ids.append(diff_id)
    if layer_diff_ids != diff_ids:
        raise ValueError(f"{label} empty report layers do not match the image config")
    return metadata


def validate_trivy_report(
    payload: object,
    *,
    label: str,
    expected_version: str,
    expected_artifact_type: str,
    expected_artifact_name: str | None = None,
) -> dict:
    if not isinstance(payload, dict):
        raise ValueError(f"{label} report is not an object")
    if payload.get("SchemaVersion") != 2:
        raise ValueError(f"{label} report has an unsupported schema")
    trivy = payload.get("Trivy")
    if not isinstance(trivy, dict) or trivy.get("Version") != expected_version:
        raise ValueError(f"{label} report does not identify locked Trivy {expected_version}")
    if payload.get("ArtifactType") != expected_artifact_type:
        raise ValueError(f"{label} report has the wrong artifact type")
    if expected_artifact_type == "container_image" and not SHA256_ID.fullmatch(
        str(payload.get("ArtifactID", ""))
    ):
        raise ValueError(f"{label} report has no immutable artifact ID")
    if not isinstance(payload.get("ArtifactName"), str) or not payload["ArtifactName"]:
        raise ValueError(f"{label} report has no artifact name")
    if expected_artifact_name is not None and payload["ArtifactName"] != expected_artifact_name:
        raise ValueError(f"{label} report does not identify the expected image reference")
    report_id = payload.get("ReportID")
    if not isinstance(report_id, str) or REPORT_ID.fullmatch(report_id) is None:
        raise ValueError(f"{label} report has an invalid Trivy UUIDv7 report ID")
    validate_created_at(payload.get("CreatedAt"), label=label)
    if "Results" not in payload:
        payload = {**payload, "Results": []}
    elif not isinstance(payload["Results"], list):
        raise ValueError(f"{label} report results are not an array")
    if not payload["Results"]:
        if expected_artifact_type != "container_image":
            raise ValueError(f"{label} filesystem report has no results")
        complete_image_metadata(payload, label=label)
    for result_index, result in enumerate(payload["Results"]):
        if not isinstance(result, dict):
            raise ValueError(f"{label} result {result_index} is not an object")
        for field in ("Target", "Class", "Type"):
            if not isinstance(result.get(field), str) or not result[field]:
                raise ValueError(f"{label} result {result_index} has no {field}")
    return payload


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--inventory", type=Path, required=True)
    parser.add_argument("--actionable-vulnerabilities", type=Path, required=True)
    parser.add_argument("--secrets", type=Path, required=True)
    parser.add_argument("--misconfigurations", type=Path)
    parser.add_argument("--sbom", type=Path, required=True)
    parser.add_argument("--image-source", choices=("repository-build", "external"), required=True)
    parser.add_argument("--expected-artifact-name", required=True)
    parser.add_argument("--expected-image-id", required=True)
    arguments = parser.parse_args()

    try:
        if arguments.image_source == "repository-build" and arguments.misconfigurations is None:
            raise ValueError("repository-built image has no Dockerfile misconfiguration report")
        if arguments.image_source == "external" and arguments.misconfigurations is not None:
            raise ValueError("external image must not claim a repository Dockerfile report")
        if not SHA256_ID.fullmatch(arguments.expected_image_id):
            raise ValueError("expected local image ID is malformed")
        inventory_payload = load_json(arguments.inventory)
        actionable_payload = load_json(arguments.actionable_vulnerabilities)
        secret_payload = load_json(arguments.secrets)
        sbom = load_json(arguments.sbom)
        with (ROOT / "versions.lock").open("rb") as handle:
            expected_version = tomllib.load(handle)["security"]["trivy"]["version"]
        inventory = validate_trivy_report(
            inventory_payload,
            label="inventory",
            expected_version=expected_version,
            expected_artifact_type="container_image",
            expected_artifact_name=arguments.expected_artifact_name,
        )
        actionable = validate_trivy_report(
            actionable_payload,
            label="actionable vulnerability",
            expected_version=expected_version,
            expected_artifact_type="container_image",
            expected_artifact_name=arguments.expected_artifact_name,
        )
        secret_report = validate_trivy_report(
            secret_payload,
            label="secret",
            expected_version=expected_version,
            expected_artifact_type="container_image",
            expected_artifact_name=arguments.expected_artifact_name,
        )
        misconfigurations = None
        if arguments.misconfigurations is not None:
            misconfigurations = validate_trivy_report(
                load_json(arguments.misconfigurations),
                label="misconfiguration",
                expected_version=expected_version,
                expected_artifact_type="filesystem",
            )
        inventory_vulnerabilities, _ = findings(inventory, label="inventory")
        actionable_vulnerabilities, actionable_secrets = findings(
            actionable, label="actionable vulnerability"
        )
        secret_vulnerabilities, secret_findings = findings(secret_report, label="secret")
    except ValueError as error:
        print(f"Container scan receipt failed closed: {error}", file=sys.stderr)
        return 1
    except (KeyError, OSError, tomllib.TOMLDecodeError) as error:
        print(f"Container scan receipt failed closed: {error}", file=sys.stderr)
        return 1

    artifact_ids = {
        inventory.get("ArtifactID"),
        actionable.get("ArtifactID"),
        secret_report.get("ArtifactID"),
    }
    if len(artifact_ids) != 1:
        print(
            "Container vulnerability and secret reports describe different artifacts.",
            file=sys.stderr,
        )
        return 1
    inventory_metadata = inventory.get("Metadata")
    actionable_metadata = actionable.get("Metadata")
    secret_metadata = secret_report.get("Metadata")
    if not all(
        isinstance(metadata, dict)
        for metadata in (inventory_metadata, actionable_metadata, secret_metadata)
    ):
        print("Container reports have no image metadata.", file=sys.stderr)
        return 1
    image_id = inventory_metadata.get("ImageID")
    if not isinstance(image_id, str) or not SHA256_ID.fullmatch(image_id):
        print("Container inventory has no immutable image ID.", file=sys.stderr)
        return 1
    if image_id != arguments.expected_image_id:
        print("Container reports do not identify the inspected local image ID.", file=sys.stderr)
        return 1
    if actionable_metadata.get("ImageID") != image_id or secret_metadata.get("ImageID") != image_id:
        print(
            "Container vulnerability and secret reports have different image IDs.", file=sys.stderr
        )
        return 1

    if actionable_vulnerabilities or actionable_secrets:
        print(
            "Actionable vulnerability report is not empty after a successful gate.",
            file=sys.stderr,
        )
        return 1
    if secret_vulnerabilities or secret_findings:
        print("All-severity secret report is not empty after a successful gate.", file=sys.stderr)
        return 1
    if not isinstance(sbom, dict) or sbom.get("bomFormat") != "CycloneDX":
        print("Container SBOM is not a CycloneDX document.", file=sys.stderr)
        return 1
    sbom_metadata = sbom.get("metadata")
    if not isinstance(sbom_metadata, dict):
        print("Container SBOM has no metadata.", file=sys.stderr)
        return 1
    sbom_component = sbom_metadata.get("component")
    sbom_purl = sbom_component.get("purl", "") if isinstance(sbom_component, dict) else ""
    if not isinstance(sbom_component, dict) or sbom_component.get("type") != "container":
        print("Container SBOM has no root container component.", file=sys.stderr)
        return 1
    purl_match = CONTAINER_PURL.fullmatch(sbom_purl) if isinstance(sbom_purl, str) else None
    if purl_match is None or purl_match.group(1) != image_id.removeprefix("sha256:"):
        print("Container SBOM does not bind the scanned image ID.", file=sys.stderr)
        return 1
    tools = sbom_metadata.get("tools")
    tool_components = tools.get("components", []) if isinstance(tools, dict) else []
    if not any(
        isinstance(tool, dict)
        and tool.get("name") == "trivy"
        and tool.get("version") == expected_version
        for tool in tool_components
    ):
        print("Container SBOM does not identify the locked Trivy version.", file=sys.stderr)
        return 1
    components = sbom.get("components")
    if not isinstance(components, list):
        print("Container SBOM has no component inventory array.", file=sys.stderr)
        return 1
    severities = {str(item.get("Severity", "")).upper() for item in inventory_vulnerabilities}
    if not severities.issubset({"HIGH", "CRITICAL"}):
        print("Container inventory contains severity outside the policy scope.", file=sys.stderr)
        return 1
    if misconfigurations is not None:
        dockerfile_results = [
            result
            for result in misconfigurations["Results"]
            if isinstance(result, dict)
            and result.get("Class") == "config"
            and result.get("Type") == "dockerfile"
        ]
        if len(dockerfile_results) != 1:
            print(
                "Container misconfiguration report has no unique Dockerfile result.",
                file=sys.stderr,
            )
            return 1
        summary = dockerfile_results[0].get("MisconfSummary")
        if (
            not isinstance(summary, dict)
            or summary.get("Failures") != 0
            or not isinstance(summary.get("Successes"), int)
            or summary["Successes"] <= 0
        ):
            print(
                "Container misconfiguration report did not pass real Dockerfile checks.",
                file=sys.stderr,
            )
            return 1
    configuration_status = (
        "passing Dockerfile checks, " if misconfigurations is not None else "external image, "
    )
    print(
        f"Container reports validated for {inventory['ArtifactName']}: "
        f"{len(inventory_vulnerabilities)} current "
        f"high/critical inventory findings, zero actionable vulnerabilities, "
        f"zero all-severity secret findings, "
        f"{configuration_status}"
        f"{len(components)} SBOM components."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
