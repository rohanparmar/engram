#!/usr/bin/env python3
"""Validate the split Trivy vulnerability, secret, configuration, and SBOM receipts."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import sys
import tomllib


ROOT = Path(__file__).resolve().parents[1]
SHA256_ID = re.compile(r"sha256:[0-9a-f]{64}")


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
    if not isinstance(payload.get("ReportID"), str) or not payload["ReportID"]:
        raise ValueError(f"{label} report has no report ID")
    if not isinstance(payload.get("CreatedAt"), str) or not payload["CreatedAt"]:
        raise ValueError(f"{label} report has no creation time")
    if "Results" not in payload:
        metadata = payload.get("Metadata")
        layers = metadata.get("Layers") if isinstance(metadata, dict) else None
        if (
            not isinstance(metadata, dict)
            or not isinstance(metadata.get("Size"), int)
            or metadata["Size"] <= 0
            or not isinstance(metadata.get("ImageConfig"), dict)
            or not isinstance(layers, list)
            or not layers
            or any(
                not isinstance(layer, dict) or not SHA256_ID.fullmatch(str(layer.get("Digest", "")))
                for layer in layers
            )
        ):
            raise ValueError(f"{label} report has neither results nor complete image metadata")
        payload = {**payload, "Results": []}
    elif not isinstance(payload["Results"], list):
        raise ValueError(f"{label} report results are not an array")
    for result_index, result in enumerate(payload["Results"]):
        if not isinstance(result, dict):
            raise ValueError(f"{label} result {result_index} is not an object")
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
    if image_id.removeprefix("sha256:") not in str(sbom_purl):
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
