#!/usr/bin/env python3
"""Validate the split Trivy vulnerability, secret, configuration, and SBOM receipts."""

from __future__ import annotations

import argparse
from collections import Counter
from datetime import datetime, timezone
import hashlib
import json
from pathlib import Path
import re
import sys
import tomllib

from verify_container_image_inventory import local_development_risk_acceptance, verify_inspect


ROOT = Path(__file__).resolve().parents[1]
SHA256_ID = re.compile(r"sha256:[0-9a-f]{64}")
EOSL_MISSING = object()
REPORT_ID = re.compile(r"[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}")
RFC3339_TIME = re.compile(
    r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}"
    r"(?:[.][0-9]{1,9})?(?:Z|[+-][0-9]{2}:[0-9]{2})"
)
CONTAINER_PURL = re.compile(r"pkg:oci/[^@?#]+@sha256:([0-9a-f]{64})(?:[?][^#]+)?(?:#.*)?")
REPOSITORY_DIGEST = re.compile(r"[^@\s]+@sha256:([0-9a-f]{64})")
CYCLONEDX_SCHEMA = "http://cyclonedx.org/schema/bom-1.6.schema.json"
CYCLONEDX_SERIAL_NUMBER = re.compile(
    r"urn:uuid:[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}"
)
CYCLONEDX_COMPONENT_UUID = re.compile(
    r"[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}"
)
CYCLONEDX_HASH_LENGTHS = {
    "MD-5": 32,
    "SHA-1": 40,
    "SHA-256": 64,
    "SHA-384": 96,
    "SHA-512": 128,
    "SHA3-256": 64,
    "SHA3-384": 96,
    "SHA3-512": 128,
    "BLAKE2b-256": 64,
    "BLAKE2b-384": 96,
    "BLAKE2b-512": 128,
    "BLAKE3": 64,
}
TRIVY_DIGEST_ALGORITHMS = {
    "md5": "MD-5",
    "sha1": "SHA-1",
    "sha256": "SHA-256",
    "sha384": "SHA-384",
    "sha512": "SHA-512",
    "sha3-256": "SHA3-256",
    "sha3-384": "SHA3-384",
    "sha3-512": "SHA3-512",
    "blake2b-256": "BLAKE2b-256",
    "blake2b-384": "BLAKE2b-384",
    "blake2b-512": "BLAKE2b-512",
    "blake3": "BLAKE3",
}
RESULT_LIST_FIELDS = (
    "Packages",
    "Vulnerabilities",
    "Secrets",
    "Misconfigurations",
    "Licenses",
    "CustomResources",
)
GRAFANA_VEX_ADVISORIES = {
    "CVE-2026-21728": {
        "aliases": ["GHSA-p4r4-xvrq-gvmc", "GO-2026-5528"],
        "description": "Tempo query limit results in unbounded memory allocation",
        "fix_field": "tempo_query_limit_fix_revision",
        "fixed_behavior": "the bounded default",
    },
    "CVE-2026-28377": {
        "aliases": ["GHSA-ffqx-q65f-36jf", "GO-2026-5359"],
        "description": (
            "Tempo S3 SSE-C encryption key exposed in plaintext through the configuration endpoint"
        ),
        "fix_field": "tempo_ssec_fix_revision",
        "fixed_behavior": "secret redaction",
    },
}


def load_json(path: Path) -> object:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise ValueError(f"cannot read {path}: {error}") from error


def docker_image_identity(payload: object) -> tuple[str, list[str], list[str], list[str]]:
    if not isinstance(payload, list) or len(payload) != 1 or not isinstance(payload[0], dict):
        raise ValueError("Docker inspect evidence must contain exactly one image object")
    image = payload[0]
    image_id = image.get("Id")
    if not isinstance(image_id, str) or SHA256_ID.fullmatch(image_id) is None:
        raise ValueError("Docker inspect evidence has no immutable image ID")
    rootfs = image.get("RootFS")
    if not isinstance(rootfs, dict) or rootfs.get("Type") != "layers":
        raise ValueError("Docker inspect evidence has a malformed root filesystem")
    diff_ids = rootfs.get("Layers")
    if (
        not isinstance(diff_ids, list)
        or not diff_ids
        or any(
            not isinstance(value, str) or SHA256_ID.fullmatch(value) is None for value in diff_ids
        )
    ):
        raise ValueError("Docker inspect evidence has malformed immutable layer diff IDs")
    references: dict[str, list[str]] = {}
    for field in ("RepoTags", "RepoDigests"):
        values = image.get(field)
        if values is None:
            values = []
        if (
            not isinstance(values, list)
            or any(not isinstance(value, str) or not value for value in values)
            or len(values) != len(set(values))
        ):
            raise ValueError(f"Docker inspect evidence has malformed {field}")
        references[field] = values
    return image_id, diff_ids, references["RepoTags"], references["RepoDigests"]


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


def vulnerability_advisory_ids(items: list[dict], *, label: str) -> set[str]:
    advisory_ids: set[str] = set()
    for index, item in enumerate(items):
        advisory_id = item.get("VulnerabilityID")
        if not isinstance(advisory_id, str) or not advisory_id:
            raise ValueError(f"{label} finding {index} has no advisory ID")
        advisory_ids.add(advisory_id)
    return advisory_ids


def accepted_actionable_advisories(
    acceptance: dict | None,
    *,
    image_id: str,
    image_source: str,
    image_reference: str,
    observed: set[str],
) -> set[str]:
    if acceptance is None:
        return set()
    now = datetime.now(timezone.utc)
    approved_at = datetime.fromisoformat(acceptance["approved_at"][:-1] + "+00:00")
    expires_at = datetime.fromisoformat(acceptance["expires_at"][:-1] + "+00:00")
    if now < approved_at:
        raise ValueError("local-development risk acceptance is not yet effective")
    if now >= expires_at:
        raise ValueError("local-development risk acceptance has expired")

    accepted_image = next((item for item in acceptance["images"] if item["id"] == image_id), None)
    if accepted_image is None:
        return set()
    if accepted_image["source"] != image_source:
        raise ValueError("risk acceptance image source does not match the scan receipt")
    if accepted_image["compose_reference"] != image_reference:
        raise ValueError("risk acceptance image reference does not match the scan receipt")
    accepted = set(accepted_image["advisory_ids"])
    unaccepted = sorted(observed - accepted)
    missing = sorted(accepted - observed)
    if unaccepted:
        raise ValueError(f"unaccepted advisory IDs are present: {unaccepted}")
    if missing:
        raise ValueError(f"accepted advisory IDs missing from the exact receipt: {missing}")
    return accepted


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
        raise ValueError(f"{label} report has no complete image metadata")
    image_id = metadata.get("ImageID")
    reference = metadata.get("Reference")
    size = metadata.get("Size")
    image_config = metadata.get("ImageConfig")
    layers = metadata.get("Layers")
    diff_ids = metadata.get("DiffIDs")
    os_metadata = metadata.get("OS")
    if (
        isinstance(os_metadata, dict)
        and "EOSL" in os_metadata
        and type(os_metadata["EOSL"]) is not bool
    ):
        raise ValueError(f"{label} report has a malformed EOSL annotation")
    if not isinstance(image_id, str) or SHA256_ID.fullmatch(image_id) is None:
        raise ValueError(f"{label} report has no immutable metadata image ID")
    if not isinstance(reference, str) or not reference:
        raise ValueError(f"{label} report has no scanned-image metadata reference")
    if isinstance(size, bool) or not isinstance(size, int) or size <= 0:
        raise ValueError(f"{label} report has no positive image size")
    if not isinstance(image_config, dict):
        raise ValueError(f"{label} report has no complete image config")
    if not isinstance(image_config.get("architecture"), str) or not image_config["architecture"]:
        raise ValueError(f"{label} report has a malformed image architecture")
    if not isinstance(image_config.get("os"), str) or not image_config["os"]:
        raise ValueError(f"{label} report has a malformed image operating system")
    if not isinstance(image_config.get("config"), dict):
        raise ValueError(f"{label} report has a malformed runtime image config")
    rootfs = image_config.get("rootfs")
    if not isinstance(rootfs, dict) or rootfs.get("type") != "layers":
        raise ValueError(f"{label} report has a malformed image root filesystem")
    rootfs_diff_ids = rootfs.get("diff_ids")
    if (
        not isinstance(diff_ids, list)
        or not diff_ids
        or any(
            not isinstance(value, str) or SHA256_ID.fullmatch(value) is None for value in diff_ids
        )
        or rootfs_diff_ids != diff_ids
    ):
        raise ValueError(f"{label} report has malformed immutable layer diff IDs")
    if not isinstance(layers, list) or not layers:
        raise ValueError(f"{label} report has no immutable image layers")
    layer_diff_ids: list[str] = []
    for index, layer in enumerate(layers):
        if not isinstance(layer, dict):
            raise ValueError(f"{label} report layer {index} is not an object")
        diff_id = layer.get("DiffID")
        layer_size = layer.get("Size")
        if "Digest" in layer:
            digest = layer["Digest"]
            if not isinstance(digest, str) or SHA256_ID.fullmatch(digest) is None:
                raise ValueError(f"{label} report layer {index} has a malformed digest")
        if not isinstance(diff_id, str) or SHA256_ID.fullmatch(diff_id) is None:
            raise ValueError(f"{label} report layer {index} has no immutable diff ID")
        if isinstance(layer_size, bool) or not isinstance(layer_size, int) or layer_size < 0:
            raise ValueError(f"{label} report layer {index} has an invalid size")
        layer_diff_ids.append(diff_id)
    if layer_diff_ids != diff_ids:
        raise ValueError(f"{label} report layers do not match the image config")
    return metadata


def immutable_image_metadata(metadata: dict) -> dict:
    normalized = {**metadata}
    os_metadata = metadata.get("OS")
    if isinstance(os_metadata, dict):
        normalized["OS"] = {key: value for key, value in os_metadata.items() if key != "EOSL"}
    return normalized


def image_eosl(metadata: dict) -> object:
    os_metadata = metadata.get("OS")
    if not isinstance(os_metadata, dict):
        return EOSL_MISSING
    return os_metadata.get("EOSL", EOSL_MISSING)


def validate_result_content(
    result: dict,
    *,
    label: str,
    result_index: int,
    allow_experimental_modified_findings: bool = False,
) -> None:
    content_count = 0
    for field in RESULT_LIST_FIELDS:
        if field not in result:
            continue
        items = result[field]
        if not isinstance(items, list):
            raise ValueError(f"{label} result {result_index} {field} is not a list")
        if any(not isinstance(item, dict) or not item for item in items):
            raise ValueError(
                f"{label} result {result_index} {field} has an empty or non-object item"
            )
        content_count += len(items)

    if "MisconfSummary" in result:
        summary = result["MisconfSummary"]
        if not isinstance(summary, dict):
            raise ValueError(f"{label} result {result_index} has a malformed summary")
        successes = summary.get("Successes")
        failures = summary.get("Failures")
        if any(
            isinstance(value, bool) or not isinstance(value, int) or value < 0
            for value in (successes, failures)
        ):
            raise ValueError(f"{label} result {result_index} has a malformed summary")
        content_count += successes + failures

    if "ExperimentalModifiedFindings" in result:
        if not allow_experimental_modified_findings:
            raise ValueError(
                f"{label} result {result_index} contains unexpected experimental findings"
            )
        modified = result["ExperimentalModifiedFindings"]
        if not isinstance(modified, list) or any(
            not isinstance(item, dict) or not item for item in modified
        ):
            raise ValueError(f"{label} result {result_index} has malformed experimental findings")
        content_count += len(modified)

    if content_count == 0:
        raise ValueError(f"{label} result {result_index} has no substantive scan content")


def validate_trivy_report(
    payload: object,
    *,
    label: str,
    expected_version: str,
    expected_artifact_type: str,
    expected_artifact_name: str | None = None,
    allow_experimental_modified_findings: bool = False,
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
    if expected_artifact_type == "container_image":
        complete_image_metadata(payload, label=label)
    if "Results" not in payload:
        payload = {**payload, "Results": []}
    elif not isinstance(payload["Results"], list):
        raise ValueError(f"{label} report results are not an array")
    if not payload["Results"] and expected_artifact_type != "container_image":
        raise ValueError(f"{label} filesystem report has no results")
    for result_index, result in enumerate(payload["Results"]):
        if not isinstance(result, dict):
            raise ValueError(f"{label} result {result_index} is not an object")
        for field in ("Target", "Class", "Type"):
            if not isinstance(result.get(field), str) or not result[field]:
                raise ValueError(f"{label} result {result_index} has no {field}")
        validate_result_content(
            result,
            label=label,
            result_index=result_index,
            allow_experimental_modified_findings=allow_experimental_modified_findings,
        )
    return payload


def grafana_openvex_contract(grafana: dict) -> dict:
    version = grafana["version"]
    issued_at = grafana["tempo_vex_issued_at"]
    tempo_revision = grafana["tempo_source_revision"]
    tempo_purl = f"pkg:golang/github.com/grafana/tempo@{grafana['tempo_module_version']}"
    document_id = f"https://engram.dev/security/vex/grafana/{version}/tempo"
    statements = []
    for advisory_id, advisory in GRAFANA_VEX_ADVISORIES.items():
        fix = grafana[advisory["fix_field"]]
        statements.append(
            {
                "@id": f"{document_id}/{advisory_id}",
                "version": 1,
                "timestamp": issued_at,
                "last_updated": issued_at,
                "vulnerability": {
                    "@id": f"https://nvd.nist.gov/vuln/detail/{advisory_id}",
                    "name": advisory_id,
                    "aliases": advisory["aliases"],
                    "description": advisory["description"],
                },
                "products": [
                    {
                        "@id": tempo_purl,
                        "identifiers": {"purl": tempo_purl},
                    }
                ],
                "status": "fixed",
                "status_notes": (
                    f"The exact embedded Tempo revision {tempo_revision} descends from "
                    f"upstream fix {fix} and contains {advisory['fixed_behavior']}."
                ),
                "impact_statement": (
                    "This statement applies only to the exact Tempo PURL and must be "
                    "revalidated when Grafana's resolved module version or source input changes."
                ),
            }
        )
    return {
        "@context": "https://openvex.dev/ns/v0.2.0",
        "@id": document_id,
        "author": "Engram project",
        "role": "Downstream integrator",
        "timestamp": issued_at,
        "last_updated": issued_at,
        "version": 1,
        "tooling": "Trivy 0.70.0; Engram container scan receipt verifier",
        "statements": statements,
    }


def finding_purl(finding: dict, *, label: str) -> str:
    identifier = finding.get("PkgIdentifier")
    purl = identifier.get("PURL") if isinstance(identifier, dict) else finding.get("PURL")
    if not isinstance(purl, str) or not purl:
        raise ValueError(f"{label} has no package PURL")
    return purl


def finding_receipt(result: dict, finding: dict) -> str:
    return json.dumps(
        {
            "Target": result.get("Target"),
            "Class": result.get("Class"),
            "Type": result.get("Type"),
            "Finding": finding,
        },
        sort_keys=True,
        separators=(",", ":"),
    )


def validate_grafana_vex(
    *,
    document_path: Path,
    adjudicated_path: Path,
    inventory: dict,
    actionable: dict,
    expected_version: str,
    expected_artifact_name: str,
    image_id: str,
    image_source: str,
    image_reference: str,
    grafana: dict,
) -> tuple[dict, int, str]:
    if image_id != "grafana" or image_source != "repository-build":
        raise ValueError("VEX adjudication is restricted to the repository-built Grafana image")
    if image_reference != "engram-security-grafana:local":
        raise ValueError(
            "Grafana VEX image reference differs from the exact security-build identity"
        )
    try:
        document_bytes = document_path.read_bytes()
    except OSError as error:
        raise ValueError(f"cannot read {document_path}: {error}") from error
    if hashlib.sha256(document_bytes).hexdigest() != grafana["tempo_vex_sha256"]:
        raise ValueError("Grafana OpenVEX document differs from its exact SHA-256 lock")
    document = load_json(document_path)
    validate_created_at(grafana["tempo_vex_issued_at"], label="Grafana OpenVEX")
    if document != grafana_openvex_contract(grafana):
        raise ValueError("Grafana OpenVEX document differs from the exact reviewed contract")

    adjudicated = validate_trivy_report(
        load_json(adjudicated_path),
        label="VEX-adjudicated vulnerability",
        expected_version=expected_version,
        expected_artifact_type="container_image",
        expected_artifact_name=expected_artifact_name,
        allow_experimental_modified_findings=True,
    )
    inventory_receipts: Counter[str] = Counter()
    for result in inventory["Results"]:
        for finding in result.get("Vulnerabilities", []):
            inventory_receipts[finding_receipt(result, finding)] += 1

    raw_receipts: Counter[str] = Counter()
    raw_advisories: set[str] = set()
    tempo_purl = f"pkg:golang/github.com/grafana/tempo@{grafana['tempo_module_version']}"
    for result in actionable["Results"]:
        for finding in result.get("Vulnerabilities", []):
            advisory_id = finding.get("VulnerabilityID")
            if not isinstance(advisory_id, str):
                raise ValueError("raw Grafana actionable finding has no advisory ID")
            if finding_purl(finding, label=f"raw {advisory_id} finding") != tempo_purl:
                raise ValueError("raw Grafana actionable finding differs from the exact Tempo PURL")
            raw_advisories.add(advisory_id)
            raw_receipts[finding_receipt(result, finding)] += 1
    if inventory_receipts != raw_receipts:
        raise ValueError("raw Grafana inventory differs from the actionable report")
    if raw_advisories != set(GRAFANA_VEX_ADVISORIES) or sum(raw_receipts.values()) != 2:
        raise ValueError("raw Grafana actionable report differs from the two reviewed Tempo CVEs")

    modified_receipts: Counter[str] = Counter()
    modified_advisories: set[str] = set()
    residual_vulnerabilities, residual_secrets = findings(
        adjudicated, label="VEX-adjudicated vulnerability"
    )
    if residual_vulnerabilities or residual_secrets:
        raise ValueError("VEX-adjudicated Grafana report retains ordinary findings")
    for result_index, result in enumerate(adjudicated["Results"]):
        for modified_index, modified in enumerate(result.get("ExperimentalModifiedFindings", [])):
            label = f"VEX-adjudicated result {result_index} finding {modified_index}"
            if (
                modified.get("Type") != "vulnerability"
                or modified.get("Status") != "fixed"
                or modified.get("Statement") != ""
                or modified.get("Source") != str(document_path)
            ):
                raise ValueError(f"{label} has a malformed Trivy VEX disposition")
            finding = modified.get("Finding")
            if not isinstance(finding, dict):
                raise ValueError(f"{label} does not retain the raw finding")
            advisory_id = finding.get("VulnerabilityID")
            if not isinstance(advisory_id, str):
                raise ValueError(f"{label} has no advisory ID")
            if finding_purl(finding, label=label) != tempo_purl:
                raise ValueError(f"{label} differs from the exact Tempo PURL")
            modified_advisories.add(advisory_id)
            modified_receipts[finding_receipt(result, finding)] += 1
    if modified_advisories != set(GRAFANA_VEX_ADVISORIES):
        raise ValueError("Trivy did not apply both exact Grafana Tempo VEX statements")
    if modified_receipts != raw_receipts:
        raise ValueError("VEX-modified Grafana findings differ from the retained raw report")
    return adjudicated, sum(modified_receipts.values()), tempo_purl


def component_property_values(component: dict, name: str) -> list[str]:
    properties = component.get("properties")
    if not isinstance(properties, list):
        raise ValueError("CycloneDX root component has no Trivy properties")
    values: list[str] = []
    for index, item in enumerate(properties):
        if (
            not isinstance(item, dict)
            or not isinstance(item.get("name"), str)
            or not isinstance(item.get("value"), str)
        ):
            raise ValueError(f"CycloneDX root property {index} is malformed")
        if item["name"] == name:
            values.append(item["value"])
    return values


def require_single_component_property(component: dict, name: str, expected: str) -> None:
    if component_property_values(component, name) != [expected]:
        raise ValueError(f"CycloneDX root component has invalid {name} binding")


def trivy_package_digest(
    package: dict, *, result_index: int, package_index: int
) -> tuple[str, str] | None:
    digest = package.get("Digest")
    if digest is None:
        return None
    if not isinstance(digest, str) or ":" not in digest:
        raise ValueError(
            f"inventory result {result_index} package {package_index} has malformed digest"
        )
    algorithm, content = digest.split(":", maxsplit=1)
    cyclonedx_algorithm = TRIVY_DIGEST_ALGORITHMS.get(algorithm)
    expected_length = (
        CYCLONEDX_HASH_LENGTHS.get(cyclonedx_algorithm) if cyclonedx_algorithm is not None else None
    )
    if expected_length is None or re.fullmatch(f"[0-9a-f]{{{expected_length}}}", content) is None:
        raise ValueError(
            f"inventory result {result_index} package {package_index} has malformed digest"
        )
    return cyclonedx_algorithm, content


def trivy_package_inventory(
    report: dict,
) -> dict[str, dict[tuple[str, ...], dict]]:
    targeted_scopes: dict[tuple[str, ...], dict] = {}
    direct_scopes: dict[tuple[str, ...], dict] = {}
    for result_index, result in enumerate(report["Results"]):
        result_class = result["Class"]
        result_type = result["Type"]
        if result_class not in {"os-pkgs", "lang-pkgs"}:
            if result.get("Packages"):
                raise ValueError(
                    f"inventory result {result_index} has packages in unsupported class {result_class}"
                )
            continue
        packages = result.get("Packages")
        if not isinstance(packages, list) or not packages:
            raise ValueError(
                f"inventory result {result_index} has no complete Trivy package inventory"
            )
        if result_class == "os-pkgs":
            os_metadata = report["Metadata"].get("OS")
            if (
                not isinstance(os_metadata, dict)
                or not isinstance(os_metadata.get("Family"), str)
                or not os_metadata["Family"]
                or not isinstance(os_metadata.get("Name"), str)
                or not os_metadata["Name"]
            ):
                raise ValueError("inventory OS package result has no complete OS metadata")
            target = (
                result_class,
                result_type,
                "operating-system",
                os_metadata["Family"],
                os_metadata["Name"],
            )
        else:
            target = (
                result_class,
                result_type,
                "application",
                result["Target"],
                "",
            )
        packages_by_id: dict[str, dict] = {}
        for package_index, package in enumerate(packages):
            if not isinstance(package, dict):
                raise ValueError(
                    f"inventory result {result_index} package {package_index} is malformed"
                )
            identifier = package.get("Identifier")
            purl = identifier.get("PURL") if isinstance(identifier, dict) else None
            uid = identifier.get("UID") if isinstance(identifier, dict) else None
            package_id = package.get("ID")
            name = package.get("Name")
            version = package.get("Version")
            if (
                not isinstance(uid, str)
                or not uid
                or not isinstance(package_id, str)
                or not package_id
                or not isinstance(name, str)
                or not name
                or (version is not None and (not isinstance(version, str) or not version))
            ):
                raise ValueError(
                    f"inventory result {result_index} package {package_index} has incomplete identity"
                )
            if purl is not None and (not isinstance(purl, str) or not purl.startswith("pkg:")):
                raise ValueError(
                    f"inventory result {result_index} package {package_index} has malformed purl"
                )
            if purl is None and result_type != "gobinary":
                raise ValueError(
                    f"inventory result {result_index} package {package_index} has no purl"
                )
            component_group = ""
            component_name = name
            if result_type == "node-pkg" and name.startswith("@") and "/" in name:
                component_group, component_name = name.split("/", maxsplit=1)
            licenses = package.get("Licenses")
            if licenses is None:
                normalized_licenses: tuple[str, ...] = ()
            elif (
                isinstance(licenses, list)
                and all(isinstance(license_name, str) and license_name for license_name in licenses)
                and len(licenses) == len(set(licenses))
            ):
                normalized_licenses = tuple(sorted(licenses))
            else:
                raise ValueError(
                    f"inventory result {result_index} package {package_index} has malformed licenses"
                )
            file_path = package.get("FilePath")
            if file_path is not None and (
                not isinstance(file_path, str)
                or not file_path
                or file_path.startswith("/")
                or any(part in {"", ".", ".."} for part in file_path.split("/"))
            ):
                raise ValueError(
                    f"inventory result {result_index} package {package_index} has malformed file path"
                )
            if result_type == "node-pkg" and file_path is None:
                raise ValueError(
                    f"inventory result {result_index} package {package_index} has no Node package file path"
                )
            relationship = package.get("Relationship")
            if relationship not in {None, "direct", "root"}:
                raise ValueError(
                    f"inventory result {result_index} package {package_index} has unknown relationship"
                )
            depends_on = package.get("DependsOn")
            if depends_on is None:
                normalized_dependency_ids: tuple[str, ...] = ()
            elif (
                isinstance(depends_on, list)
                and all(isinstance(item, str) and item for item in depends_on)
                and len(depends_on) == len(set(depends_on))
            ):
                normalized_dependency_ids = tuple(sorted(depends_on))
            else:
                raise ValueError(
                    f"inventory result {result_index} package {package_index} has malformed dependencies"
                )
            layer = package.get("Layer")
            if not isinstance(layer, dict):
                raise ValueError(
                    f"inventory result {result_index} package {package_index} has no package layer"
                )
            layer_digest = layer.get("Digest", "")
            layer_diff_id = layer.get("DiffID", "")
            if (
                not isinstance(layer_digest, str)
                or SHA256_ID.fullmatch(layer_digest) is None
                or not isinstance(layer_diff_id, str)
                or SHA256_ID.fullmatch(layer_diff_id) is None
            ):
                raise ValueError(
                    f"inventory result {result_index} package {package_index} has incomplete layer identity"
                )
            digest = trivy_package_digest(
                package, result_index=result_index, package_index=package_index
            )
            if result_type in {"alpine", "node-pkg"} and digest is None:
                raise ValueError(
                    f"inventory result {result_index} package {package_index} has no package digest"
                )
            if result_type == "alpine" and not normalized_licenses:
                raise ValueError(
                    f"inventory result {result_index} package {package_index} has no package license"
                )
            record = {
                "id": package_id,
                "purl": purl,
                "name": component_name,
                "group": component_group,
                "version": version,
                "licenses": normalized_licenses,
                "package_type": result_type,
                "result_class": result_class,
                "layer_digest": layer_digest,
                "layer_diff_id": layer_diff_id,
                "file_path": file_path,
                "digest": digest,
                "uid": uid,
                "relationship": relationship,
                "dependency_ids": normalized_dependency_ids,
            }
            if package_id in packages_by_id:
                raise ValueError(
                    f"inventory result {result_index} has duplicate package ID {package_id}"
                )
            packages_by_id[package_id] = record

        if result_class == "os-pkgs" or result_type == "node-pkg":
            if not any(record["licenses"] for record in packages_by_id.values()):
                raise ValueError(f"inventory result {result_index} has no package license evidence")

        root_packages: list[str] = []
        depended_on_packages: set[str] = set()
        for package_id, record in packages_by_id.items():
            unknown_dependencies = set(record["dependency_ids"]) - set(packages_by_id)
            if unknown_dependencies:
                raise ValueError(
                    f"inventory result {result_index} package {package_id} depends on unknown "
                    f"package ID {sorted(unknown_dependencies)[0]}"
                )
            if package_id in record["dependency_ids"]:
                raise ValueError(
                    f"inventory result {result_index} package {package_id} depends on itself"
                )
            depended_on_packages.update(record["dependency_ids"])
            if record["relationship"] == "root":
                root_packages.append(package_id)

        if result_class == "os-pkgs":
            root_packages = sorted(set(packages_by_id) - depended_on_packages)
        elif root_packages:
            root_packages.sort()
        else:
            if result_type != "node-pkg":
                raise ValueError(
                    f"inventory result {result_index} has packages without a supported scan target"
                )
            if target in direct_scopes:
                raise ValueError("inventory contains a duplicate direct package scan scope")
            direct_scopes[target] = {
                "packages": packages_by_id,
                "roots": tuple(sorted(packages_by_id)),
            }
            continue
        if not root_packages:
            raise ValueError(f"inventory result {result_index} has no package graph roots")
        if target in targeted_scopes:
            raise ValueError("inventory contains a duplicate Trivy package scan target")
        targeted_scopes[target] = {"packages": packages_by_id, "roots": tuple(root_packages)}
    return {"targeted": targeted_scopes, "direct": direct_scopes}


def cyclonedx_license_names(component: dict) -> tuple[str, ...]:
    licenses = component.get("licenses")
    if licenses is None:
        return ()
    if not isinstance(licenses, list):
        raise ValueError("Container SBOM package has malformed licenses")
    names: list[str] = []
    for entry in licenses:
        if not isinstance(entry, dict) or set(entry) != {"license"}:
            raise ValueError("Container SBOM package has malformed licenses")
        license_data = entry["license"]
        if not isinstance(license_data, dict):
            raise ValueError("Container SBOM package has malformed licenses")
        values = [license_data.get(field) for field in ("id", "name") if field in license_data]
        if len(values) != 1 or not isinstance(values[0], str) or not values[0]:
            raise ValueError("Container SBOM package has malformed licenses")
        names.append(values[0])
    if len(names) != len(set(names)):
        raise ValueError("Container SBOM package has duplicate licenses")
    return tuple(sorted(names))


def validate_cyclonedx_package_inventory(
    components: list[dict],
    dependencies: dict[str, tuple[str, ...]],
    root_reference: str,
    inventory: dict,
) -> None:
    expected = trivy_package_inventory(inventory)
    package_components: dict[str, dict] = {}
    observed_targets: dict[tuple[str, ...], str] = {}
    for component in components:
        package_ids = component_property_values(component, "aquasecurity:trivy:PkgID")
        if package_ids:
            reference = component.get("bom-ref")
            purl = component.get("purl")
            if (
                len(package_ids) != 1
                or not isinstance(reference, str)
                or (purl is not None and (not isinstance(purl, str) or not purl.startswith("pkg:")))
            ):
                raise ValueError("Container SBOM package inventory has malformed identity")
            package_components[reference] = component
            continue

        result_classes = component_property_values(component, "aquasecurity:trivy:Class")
        result_types = component_property_values(component, "aquasecurity:trivy:Type")
        if len(result_classes) != 1 or len(result_types) != 1:
            raise ValueError("Container SBOM package inventory has an unknown component")
        version = component.get("version", "")
        reference = component.get("bom-ref")
        if (
            not isinstance(version, str)
            or not isinstance(reference, str)
            or CYCLONEDX_COMPONENT_UUID.fullmatch(reference) is None
            or "purl" in component
        ):
            raise ValueError("Container SBOM package inventory has a malformed scan target")
        target = (
            result_classes[0],
            result_types[0],
            str(component.get("type", "")),
            str(component.get("name", "")),
            version,
        )
        if target in observed_targets:
            raise ValueError("Container SBOM package inventory has a duplicate scan target")
        observed_targets[target] = reference

    if set(observed_targets) != set(expected["targeted"]):
        raise ValueError("Container SBOM package inventory differs from the Trivy inventory")

    purl_counts = Counter(
        component.get("purl") for component in package_components.values() if component.get("purl")
    )
    for reference, component in package_components.items():
        purl = component.get("purl")
        if purl is None:
            if CYCLONEDX_COMPONENT_UUID.fullmatch(reference) is None:
                raise ValueError("Container SBOM no-purl package has no occurrence UUID")
        elif purl_counts[purl] == 1:
            if reference != purl:
                raise ValueError("Container SBOM unique package reference differs from its purl")
        elif CYCLONEDX_COMPONENT_UUID.fullmatch(reference) is None:
            raise ValueError("Container SBOM repeated package purl has no occurrence UUID")

    def reachable_package_refs(start: tuple[str, ...]) -> set[str]:
        reachable: set[str] = set()
        pending = list(start)
        while pending:
            reference = pending.pop()
            if reference in reachable:
                continue
            if reference not in package_components:
                raise ValueError("Container SBOM package graph reaches a non-package component")
            reachable.add(reference)
            pending.extend(dependencies[reference])
        return reachable

    def validate_scope(
        scope: dict,
        candidate_refs: set[str],
        *,
        target_reference: str | None,
    ) -> set[str]:
        expected_packages = scope["packages"]
        observed_by_identity: dict[tuple[str | None, str], str] = {}
        for reference in candidate_refs:
            component = package_components[reference]
            package_ids = component_property_values(component, "aquasecurity:trivy:PkgID")
            identity = (component.get("purl"), package_ids[0])
            if identity in observed_by_identity:
                raise ValueError("Container SBOM package scope has duplicate occurrence identity")
            observed_by_identity[identity] = reference
        expected_identities = {
            (record["purl"], package_id) for package_id, record in expected_packages.items()
        }
        if set(observed_by_identity) != expected_identities:
            raise ValueError("Container SBOM package scope differs from the Trivy inventory")

        mapped_refs: dict[str, str] = {}
        for package_id, package in expected_packages.items():
            reference = observed_by_identity[(package["purl"], package_id)]
            mapped_refs[package_id] = reference
            component = package_components[reference]
            package_types = component_property_values(component, "aquasecurity:trivy:PkgType")
            layer_digests = component_property_values(component, "aquasecurity:trivy:LayerDigest")
            layer_diff_ids = component_property_values(component, "aquasecurity:trivy:LayerDiffID")
            file_paths = component_property_values(component, "aquasecurity:trivy:FilePath")
            if (
                component.get("type") != "library"
                or component.get("name") != package["name"]
                or component.get("group", "") != package["group"]
                or component.get("version") != package["version"]
                or package_types != [package["package_type"]]
                or cyclonedx_license_names(component) != package["licenses"]
                or layer_digests != [package["layer_digest"]]
                or layer_diff_ids != [package["layer_diff_id"]]
                or file_paths != ([package["file_path"]] if package["file_path"] else [])
            ):
                raise ValueError(f"Container SBOM package inventory differs for {package_id}")
            hashes = component.get("hashes")
            if hashes is not None and not isinstance(hashes, list):
                raise ValueError(
                    f"Container SBOM package inventory has malformed hashes for {package_id}"
                )
            hash_pairs: list[tuple[str, str]] = []
            if isinstance(hashes, list):
                for item in hashes:
                    if not isinstance(item, dict) or set(item) != {"alg", "content"}:
                        raise ValueError(
                            f"Container SBOM package inventory has malformed hashes for {package_id}"
                        )
                    algorithm = item["alg"]
                    content = item["content"]
                    expected_length = (
                        CYCLONEDX_HASH_LENGTHS.get(algorithm)
                        if isinstance(algorithm, str)
                        else None
                    )
                    if (
                        expected_length is None
                        or not isinstance(content, str)
                        or re.fullmatch(f"[0-9a-f]{{{expected_length}}}", content) is None
                    ):
                        raise ValueError(
                            f"Container SBOM package inventory has malformed hashes for {package_id}"
                        )
                    hash_pairs.append((algorithm, content))
                if len(hash_pairs) != len(set(hash_pairs)):
                    raise ValueError(
                        f"Container SBOM package inventory has duplicate hashes for {package_id}"
                    )
            expected_hashes = [package["digest"]] if package["digest"] is not None else []
            if sorted(hash_pairs) != expected_hashes:
                raise ValueError(
                    f"Container SBOM package inventory has mismatched hashes for {package_id}"
                )

        for package_id, package in expected_packages.items():
            expected_dependencies = tuple(
                sorted(mapped_refs[dependency_id] for dependency_id in package["dependency_ids"])
            )
            if dependencies[mapped_refs[package_id]] != expected_dependencies:
                raise ValueError(
                    f"Container SBOM package dependency graph differs for {package_id}"
                )
        expected_roots = tuple(sorted(mapped_refs[package_id] for package_id in scope["roots"]))
        if target_reference is not None and dependencies[target_reference] != expected_roots:
            raise ValueError("Container SBOM scan-target dependency graph differs")
        return set(mapped_refs.values())

    assigned_refs: set[str] = set()
    for target, scope in expected["targeted"].items():
        target_reference = observed_targets[target]
        scope_refs = reachable_package_refs(dependencies[target_reference])
        if assigned_refs & scope_refs:
            raise ValueError("Container SBOM package occurrence belongs to multiple scan targets")
        assigned_refs.update(validate_scope(scope, scope_refs, target_reference=target_reference))

    target_refs = set(observed_targets.values())
    root_dependencies = set(dependencies[root_reference])
    if not target_refs.issubset(root_dependencies):
        raise ValueError("Container SBOM root omits a package scan target")
    direct_refs = root_dependencies - target_refs
    direct_expected_count = sum(len(scope["packages"]) for scope in expected["direct"].values())
    if len(direct_refs) != direct_expected_count:
        raise ValueError("Container SBOM direct package inventory differs from Trivy")
    remaining_direct_refs = set(direct_refs)
    for scope in expected["direct"].values():
        identities = {
            (record["purl"], package_id) for package_id, record in scope["packages"].items()
        }
        scope_refs = {
            reference
            for reference in remaining_direct_refs
            if (
                package_components[reference].get("purl"),
                component_property_values(
                    package_components[reference], "aquasecurity:trivy:PkgID"
                )[0],
            )
            in identities
        }
        validated = validate_scope(scope, scope_refs, target_reference=None)
        assigned_refs.update(validated)
        remaining_direct_refs -= validated
    if remaining_direct_refs:
        raise ValueError("Container SBOM contains unmatched direct package occurrences")
    if assigned_refs != set(package_components):
        raise ValueError("Container SBOM contains unassigned package occurrences")


def validate_cyclonedx_sbom(
    payload: object,
    *,
    expected_version: str,
    expected_artifact_name: str,
    expected_image_id: str,
    image_metadata: dict,
    scan_reports: tuple[dict, ...],
) -> list[dict]:
    if not isinstance(payload, dict) or payload.get("bomFormat") != "CycloneDX":
        raise ValueError("Container SBOM is not a CycloneDX document")
    if payload.get("$schema") != CYCLONEDX_SCHEMA or payload.get("specVersion") != "1.6":
        raise ValueError("Container SBOM does not use the locked CycloneDX 1.6 schema")
    if payload.get("version") != 1 or isinstance(payload.get("version"), bool):
        raise ValueError("Container SBOM has an invalid CycloneDX document version")
    serial_number = payload.get("serialNumber")
    if (
        not isinstance(serial_number, str)
        or CYCLONEDX_SERIAL_NUMBER.fullmatch(serial_number) is None
    ):
        raise ValueError("Container SBOM has an invalid Trivy UUID serial number")

    metadata = payload.get("metadata")
    if not isinstance(metadata, dict):
        raise ValueError("Container SBOM has no metadata")
    validate_created_at(metadata.get("timestamp"), label="CycloneDX SBOM")
    tools = metadata.get("tools")
    tool_components = tools.get("components") if isinstance(tools, dict) else None
    if not isinstance(tool_components, list) or len(tool_components) != 1:
        raise ValueError("Container SBOM has no unique Trivy tool component")
    tool = tool_components[0]
    if (
        not isinstance(tool, dict)
        or tool.get("type") != "application"
        or tool.get("group") != "aquasecurity"
        or tool.get("name") != "trivy"
        or tool.get("version") != expected_version
        or tool.get("manufacturer") != {"name": "Aqua Security Software Ltd."}
        or "components" in tool
    ):
        raise ValueError(
            "Container SBOM does not identify the locked Trivy tool envelope component"
        )

    root = metadata.get("component")
    if (
        not isinstance(root, dict)
        or root.get("type") != "container"
        or root.get("name") != expected_artifact_name
        or "components" in root
    ):
        raise ValueError("Container SBOM has no expected root container component")
    require_single_component_property(root, "aquasecurity:trivy:ImageID", expected_image_id)
    require_single_component_property(
        root, "aquasecurity:trivy:Reference", image_metadata["Reference"]
    )
    repo_tags = image_metadata.get("RepoTags", [])
    repo_digests = image_metadata.get("RepoDigests", [])
    if not isinstance(repo_tags, list) or not isinstance(repo_digests, list):
        raise ValueError("Container SBOM has malformed repository identity metadata")
    if component_property_values(root, "aquasecurity:trivy:RepoTag") != sorted(repo_tags):
        raise ValueError("Container SBOM root repository tags do not match the image reports")
    if component_property_values(root, "aquasecurity:trivy:RepoDigest") != sorted(repo_digests):
        raise ValueError("Container SBOM root repository digests do not match the image reports")
    require_single_component_property(root, "aquasecurity:trivy:SchemaVersion", "2")
    require_single_component_property(root, "aquasecurity:trivy:Size", str(image_metadata["Size"]))
    if component_property_values(root, "aquasecurity:trivy:DiffID") != sorted(
        image_metadata["DiffIDs"]
    ):
        raise ValueError("Container SBOM root diff IDs do not match the image reports")

    root_reference = root.get("bom-ref")
    if repo_digests:
        repository_digest_values: list[str] = []
        for value in repo_digests:
            repository_digest = REPOSITORY_DIGEST.fullmatch(value)
            if repository_digest is None:
                raise ValueError("Container SBOM has a malformed repository digest inventory")
            repository_digest_values.append(repository_digest.group(1))
        root_purl = root.get("purl")
        purl_match = CONTAINER_PURL.fullmatch(root_purl) if isinstance(root_purl, str) else None
        if purl_match is None or purl_match.group(1) != repository_digest_values[0]:
            raise ValueError("Container SBOM does not bind the inspected repository digest")
        if root_reference != root_purl:
            raise ValueError("Container SBOM root reference does not equal its OCI purl")
    else:
        if "purl" in root:
            raise ValueError("Container SBOM must omit its OCI purl without repository digests")
        if (
            not isinstance(root_reference, str)
            or CYCLONEDX_COMPONENT_UUID.fullmatch(root_reference) is None
        ):
            raise ValueError("Container SBOM has no valid local-image root UUID reference")

    components = payload.get("components")
    if not isinstance(components, list) or any(
        not isinstance(component, dict) or "components" in component for component in components
    ):
        raise ValueError("Container SBOM has no valid flat component inventory array")
    component_refs = [component.get("bom-ref") for component in components]
    if any(not isinstance(reference, str) or not reference for reference in component_refs):
        raise ValueError("Container SBOM contains a component without a reference")
    if len(component_refs) != len(set(component_refs)):
        raise ValueError("Container SBOM contains duplicate component references")

    dependencies = payload.get("dependencies")
    if not isinstance(dependencies, list) or any(
        not isinstance(dependency, dict) for dependency in dependencies
    ):
        raise ValueError("Container SBOM has no valid dependency inventory array")
    dependency_inventory: dict[str, tuple[str, ...]] = {}
    known_refs = {root_reference, *component_refs}
    for index, dependency in enumerate(dependencies):
        reference = dependency.get("ref")
        depends_on = dependency.get("dependsOn")
        if (
            not isinstance(reference, str)
            or reference not in known_refs
            or not isinstance(depends_on, list)
            or any(not isinstance(target, str) or target not in known_refs for target in depends_on)
            or len(depends_on) != len(set(depends_on))
            or reference in depends_on
        ):
            raise ValueError(f"Container SBOM dependency {index} is malformed")
        if reference in dependency_inventory:
            raise ValueError("Container SBOM dependencies contain a duplicate reference")
        dependency_inventory[reference] = tuple(sorted(depends_on))
    if set(dependency_inventory) != known_refs:
        raise ValueError("Container SBOM dependencies do not cover the exact component graph")

    vulnerabilities = payload.get("vulnerabilities")
    if not isinstance(vulnerabilities, list) or any(
        not isinstance(vulnerability, dict) for vulnerability in vulnerabilities
    ):
        raise ValueError("Container SBOM has no valid vulnerability inventory array")

    if not components and any(report["Results"] for report in scan_reports):
        raise ValueError("Zero-component SBOM is not backed by three zero-package Trivy reports")
    validate_cyclonedx_package_inventory(
        components, dependency_inventory, root_reference, scan_reports[0]
    )
    return components


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--inventory", type=Path, required=True)
    parser.add_argument("--actionable-vulnerabilities", type=Path, required=True)
    parser.add_argument("--secrets", type=Path, required=True)
    parser.add_argument("--misconfigurations", type=Path)
    parser.add_argument("--expected-dockerfile")
    parser.add_argument("--sbom", type=Path, required=True)
    parser.add_argument("--image-inspect", type=Path, required=True)
    parser.add_argument("--image-source", choices=("repository-build", "external"), required=True)
    parser.add_argument("--image-id", required=True)
    parser.add_argument("--expected-image-reference", required=True)
    parser.add_argument("--vex-document", type=Path)
    parser.add_argument("--vex-adjudicated-vulnerabilities", type=Path)
    parser.add_argument(
        "--policy",
        type=Path,
        default=ROOT / "config/container-vulnerability-policy.json",
    )
    arguments = parser.parse_args()

    try:
        if arguments.image_source == "repository-build" and arguments.misconfigurations is None:
            raise ValueError("repository-built image has no Dockerfile misconfiguration report")
        if arguments.image_source == "external" and arguments.misconfigurations is not None:
            raise ValueError("external image must not claim a repository Dockerfile report")
        if (arguments.misconfigurations is None) != (arguments.expected_dockerfile is None):
            raise ValueError(
                "Dockerfile misconfiguration report and exact source must be supplied together"
            )
        if arguments.expected_dockerfile == "":
            raise ValueError("expected Dockerfile source is empty")
        image_inspect_payload = load_json(arguments.image_inspect)
        (
            inspected_image_id,
            inspected_diff_ids,
            inspected_repo_tags,
            inspected_repo_digests,
        ) = docker_image_identity(image_inspect_payload)
        if arguments.image_source == "external":
            externally_verified_image_id = verify_inspect(
                arguments.expected_image_reference, image_inspect_payload
            )
            if externally_verified_image_id != inspected_image_id:
                raise ValueError("external image identity checks disagree")
        if not arguments.expected_image_reference:
            raise ValueError("expected image reference is empty")
        if (arguments.vex_document is None) != (arguments.vex_adjudicated_vulnerabilities is None):
            raise ValueError(
                "Grafana VEX document and adjudicated report must be supplied together"
            )
        acceptance = local_development_risk_acceptance(arguments.policy)
        expected_artifact_name = inspected_image_id
        inventory_payload = load_json(arguments.inventory)
        actionable_payload = load_json(arguments.actionable_vulnerabilities)
        secret_payload = load_json(arguments.secrets)
        sbom = load_json(arguments.sbom)
        with (ROOT / "versions.lock").open("rb") as handle:
            versions = tomllib.load(handle)
        expected_version = versions["security"]["trivy"]["version"]
        inventory = validate_trivy_report(
            inventory_payload,
            label="inventory",
            expected_version=expected_version,
            expected_artifact_type="container_image",
            expected_artifact_name=expected_artifact_name,
        )
        actionable = validate_trivy_report(
            actionable_payload,
            label="actionable vulnerability",
            expected_version=expected_version,
            expected_artifact_type="container_image",
            expected_artifact_name=expected_artifact_name,
        )
        secret_report = validate_trivy_report(
            secret_payload,
            label="secret",
            expected_version=expected_version,
            expected_artifact_type="container_image",
            expected_artifact_name=expected_artifact_name,
        )
        misconfigurations = None
        if arguments.misconfigurations is not None:
            misconfigurations = validate_trivy_report(
                load_json(arguments.misconfigurations),
                label="misconfiguration",
                expected_version=expected_version,
                expected_artifact_type="filesystem",
                expected_artifact_name=arguments.expected_dockerfile,
            )
        inventory_packages = trivy_package_inventory(inventory)
        if trivy_package_inventory(actionable) != inventory_packages:
            raise ValueError("actionable package inventory differs from the full inventory")
        secret_packages = trivy_package_inventory(secret_report)
        if secret_packages["targeted"] or secret_packages["direct"]:
            if secret_packages != inventory_packages:
                raise ValueError("secret package inventory differs from the full inventory")
        inventory_vulnerabilities, _ = findings(inventory, label="inventory")
        actionable_vulnerabilities, actionable_secrets = findings(
            actionable, label="actionable vulnerability"
        )
        secret_vulnerabilities, secret_findings = findings(secret_report, label="secret")
        inventory_advisory_ids = vulnerability_advisory_ids(
            inventory_vulnerabilities, label="inventory vulnerability"
        )
        actionable_advisory_ids = vulnerability_advisory_ids(
            actionable_vulnerabilities, label="actionable vulnerability"
        )
        if not actionable_advisory_ids.issubset(inventory_advisory_ids):
            raise ValueError("actionable report contains advisory IDs absent from the inventory")
        accepted_advisory_ids = accepted_actionable_advisories(
            acceptance,
            image_id=arguments.image_id,
            image_source=arguments.image_source,
            image_reference=arguments.expected_image_reference,
            observed=actionable_advisory_ids,
        )
        vex_adjudicated = None
        vex_fixed_count = 0
        vex_tempo_purl = None
        if arguments.vex_document is not None:
            if acceptance is not None:
                raise ValueError("VEX adjudication cannot be combined with risk acceptance")
            vex_adjudicated, vex_fixed_count, vex_tempo_purl = validate_grafana_vex(
                document_path=arguments.vex_document,
                adjudicated_path=arguments.vex_adjudicated_vulnerabilities,
                inventory=inventory,
                actionable=actionable,
                expected_version=expected_version,
                expected_artifact_name=expected_artifact_name,
                image_id=arguments.image_id,
                image_source=arguments.image_source,
                image_reference=arguments.expected_image_reference,
                grafana=versions["grafana"],
            )
            if trivy_package_inventory(vex_adjudicated) != inventory_packages:
                raise ValueError(
                    "VEX-adjudicated package inventory differs from the full inventory"
                )
    except ValueError as error:
        print(f"Container scan receipt failed closed: {error}", file=sys.stderr)
        return 1
    except (KeyError, OSError, tomllib.TOMLDecodeError) as error:
        print(f"Container scan receipt failed closed: {error}", file=sys.stderr)
        return 1

    image_reports = [inventory, actionable, secret_report]
    if vex_adjudicated is not None:
        image_reports.append(vex_adjudicated)
    artifact_ids = {report.get("ArtifactID") for report in image_reports}
    if len(artifact_ids) != 1:
        print(
            "Container vulnerability and secret reports describe different artifacts.",
            file=sys.stderr,
        )
        return 1
    report_ids = {report.get("ReportID") for report in image_reports}
    if len(report_ids) != len(image_reports):
        print(
            "Container inventory, actionable, secret, and optional VEX reports must have "
            "distinct identities.",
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
    if image_id != inspected_image_id:
        print("Container reports do not identify the inspected local image ID.", file=sys.stderr)
        return 1
    if actionable_metadata.get("ImageID") != image_id or secret_metadata.get("ImageID") != image_id:
        print(
            "Container vulnerability and secret reports have different image IDs.", file=sys.stderr
        )
        return 1
    vex_metadata = vex_adjudicated.get("Metadata") if vex_adjudicated is not None else None
    if vex_metadata is not None and vex_metadata.get("ImageID") != image_id:
        print("VEX-adjudicated report has a different image ID.", file=sys.stderr)
        return 1
    immutable_inventory = immutable_image_metadata(inventory_metadata)
    inventory_eosl = image_eosl(inventory_metadata)
    actionable_eosl = image_eosl(actionable_metadata)
    secret_eosl = image_eosl(secret_metadata)
    if (
        immutable_image_metadata(actionable_metadata) != immutable_inventory
        or immutable_image_metadata(secret_metadata) != immutable_inventory
        or actionable_eosl != inventory_eosl
        or (secret_eosl is not EOSL_MISSING and secret_eosl != inventory_eosl)
        or (
            vex_metadata is not None
            and (
                immutable_image_metadata(vex_metadata) != immutable_inventory
                or image_eosl(vex_metadata) != inventory_eosl
            )
        )
    ):
        print("Container reports have different immutable image metadata.", file=sys.stderr)
        return 1
    if inventory_metadata.get("DiffIDs") != inspected_diff_ids:
        print(
            "Container reports do not match the inspected root filesystem diff IDs.",
            file=sys.stderr,
        )
        return 1
    report_references: dict[str, list[str]] = {}
    for field, inspected_values in (
        ("RepoTags", inspected_repo_tags),
        ("RepoDigests", inspected_repo_digests),
    ):
        values = inventory_metadata.get(field)
        if values is None:
            values = []
        if (
            not isinstance(values, list)
            or any(not isinstance(value, str) or not value for value in values)
            or len(values) != len(set(values))
        ):
            print(f"Container reports have malformed {field} metadata.", file=sys.stderr)
            return 1
        if sorted(values) != sorted(inspected_values):
            print(f"Container reports do not match inspected {field}.", file=sys.stderr)
            return 1
        report_references[field] = values
    if (
        arguments.image_source == "repository-build"
        and arguments.expected_image_reference not in inspected_repo_tags
    ):
        print(
            "Repository-built image inspect evidence does not expose the expected local tag.",
            file=sys.stderr,
        )
        return 1
    metadata_reference = inventory_metadata.get("Reference")
    if metadata_reference not in {
        *report_references["RepoTags"],
        *report_references["RepoDigests"],
    }:
        print(
            "Container reports do not bind Metadata.Reference to the inspected image.",
            file=sys.stderr,
        )
        return 1

    if actionable_secrets:
        print(
            "Actionable vulnerability report is not empty after a successful gate.",
            file=sys.stderr,
        )
        return 1
    if actionable_vulnerabilities and not accepted_advisory_ids and vex_fixed_count == 0:
        print(
            "Actionable vulnerability report is not empty after a successful gate.",
            file=sys.stderr,
        )
        return 1
    if secret_vulnerabilities or secret_findings:
        print("All-severity secret report is not empty after a successful gate.", file=sys.stderr)
        return 1
    try:
        components = validate_cyclonedx_sbom(
            sbom,
            expected_version=expected_version,
            expected_artifact_name=expected_artifact_name,
            expected_image_id=image_id,
            image_metadata=inventory_metadata,
            scan_reports=tuple(image_reports),
        )
    except ValueError as error:
        print(f"Container scan receipt failed closed: {error}", file=sys.stderr)
        return 1
    if vex_tempo_purl is not None:
        matching_components = [
            component
            for component in components
            if component.get("purl") == vex_tempo_purl
            and component.get("version") == versions["grafana"]["tempo_module_version"]
        ]
        if len(matching_components) != 1:
            print(
                "Container SBOM does not contain the exact VEX-adjudicated Tempo component.",
                file=sys.stderr,
            )
            return 1
    severities = {str(item.get("Severity", "")).upper() for item in inventory_vulnerabilities}
    if not severities.issubset({"HIGH", "CRITICAL"}):
        print("Container inventory contains severity outside the policy scope.", file=sys.stderr)
        return 1
    if misconfigurations is not None:
        results = misconfigurations["Results"]
        allowed_dockerfile_fields = {
            "Target",
            "Class",
            "Type",
            "MisconfSummary",
            "Misconfigurations",
        }
        if (
            len(results) != 1
            or results[0].get("Target") != Path(arguments.expected_dockerfile).name
            or results[0].get("Class") != "config"
            or results[0].get("Type") != "dockerfile"
            or not set(results[0]).issubset(allowed_dockerfile_fields)
        ):
            print(
                "Container misconfiguration report does not contain exactly one Dockerfile result.",
                file=sys.stderr,
            )
            return 1
        summary = results[0].get("MisconfSummary")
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
    actionable_status = (
        f"{len(accepted_advisory_ids)} accepted local-development-only advisory IDs"
        if accepted_advisory_ids
        else (
            f"{vex_fixed_count} VEX-fixed actionable vulnerabilities and zero residual findings"
            if vex_fixed_count
            else "zero actionable vulnerabilities"
        )
    )
    print(
        f"Container reports validated for {inventory['ArtifactName']}: "
        f"{len(inventory_vulnerabilities)} current "
        f"high/critical inventory findings, {actionable_status}, "
        f"zero all-severity secret findings, "
        f"{configuration_status}"
        f"{len(components)} SBOM components."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
