#!/usr/bin/env python3
"""Validate the rendered Compose image/build inventory and pulled references."""

from __future__ import annotations

import argparse
from datetime import datetime, timedelta, timezone
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from typing import Any


ROOT = Path(__file__).resolve().parents[1]
DEFAULT_POLICY = ROOT / "config/container-vulnerability-policy.json"
DEFAULT_COMPOSE = ROOT / "deploy/compose/docker-compose.yml"
RENDER_PROJECT = "engram-security-inventory"
IMAGE_DECLARATION = re.compile(r"^ +image: +([^#\n]+?) *$", re.MULTILINE)
ANY_IMAGE_KEY = re.compile(r"^[ \t]*image[ \t]*:", re.MULTILINE)
IMAGE_ID = re.compile(r"sha256:[0-9a-f]{64}")
EXTERNAL_REFERENCE = re.compile(
    r"docker[.]io/[a-z0-9]+(?:[._-][a-z0-9]+|/[a-z0-9]+(?:[._-][a-z0-9]+)*)*"
    r":[A-Za-z0-9_][A-Za-z0-9_.-]{0,127}@sha256:[0-9a-f]{64}"
)
LOCAL_COMPOSE_SOURCE_REFERENCE = re.compile(
    r"[$][{](ENGRAM_[A-Z0-9_]+):-([a-z0-9][a-z0-9./:_-]*)[}]"
)
LOCAL_RENDERED_REFERENCE = re.compile(
    r"[a-z0-9]+(?:[._/-][a-z0-9]+)*(?::[A-Za-z0-9_][A-Za-z0-9_.-]{0,127})"
)
IMAGE_ID_TOKEN = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")
SERVICE_TOKEN = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")
PUBLIC_ADVISORY_ID_PATTERNS = (
    re.compile(r"CVE-[0-9]{4}-[0-9]{4,}"),
    re.compile(r"GHSA(?:-[23456789cfghjmpqrvwx]{4}){3}"),
)
UTC_POLICY_TIME = re.compile(
    r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(?:[.][0-9]{1,9})?Z"
)
IMAGE_ENVIRONMENT_VARIABLE = re.compile(r"ENGRAM_[A-Z0-9_]*IMAGE[A-Z0-9_]*")
COMPOSE_NON_IMAGE_ENVIRONMENT = {
    "ENGRAM_DEV_PROJECT",
}
REPOSITORY_RUNTIME_PROFILES = {
    ("db/container", "db/container/Dockerfile", ("database",)): "database",
    (
        ".",
        "deploy/compose/migrator/Dockerfile",
        ("database-migrate",),
    ): "migrator",
    (
        "deploy/compose/otel",
        "deploy/compose/otel/Dockerfile",
        ("otel-collector",),
    ): "otel",
    (
        "deploy/compose/nats",
        "deploy/compose/nats/Dockerfile",
        ("nats",),
    ): "nats",
    (
        "deploy/compose/grafana",
        "deploy/compose/grafana/Dockerfile",
        ("grafana",),
    ): "grafana",
    (
        "deploy/compose/temporal",
        "deploy/compose/temporal/admin-tools.Dockerfile",
        ("temporal-admin", "temporal-schema"),
    ): "temporal-admin-tools",
    (
        "deploy/compose/temporal",
        "deploy/compose/temporal/server.Dockerfile",
        ("temporal",),
    ): "temporal-server",
}
RISK_ACCEPTANCE_FIELDS = {
    "id",
    "owner",
    "reviewer",
    "approved_at",
    "expires_at",
    "scope",
    "production_or_release_allowed",
    "compensating_controls",
    "removal_condition",
    "images",
}
RISK_ACCEPTANCE_IMAGE_FIELDS = {
    "id",
    "source",
    "compose_reference",
    "advisory_ids",
}


def load_json(path: Path) -> object:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise ValueError(f"cannot read {path}: {error}") from error


def bounded_text(value: object, *, label: str, maximum: int = 512) -> str:
    if (
        not isinstance(value, str)
        or not value
        or value != value.strip()
        or len(value) > maximum
        or any(character in value for character in "\t\r\n\0")
    ):
        raise ValueError(f"{label} must be bounded non-empty text")
    return value


def utc_policy_time(value: object, *, label: str) -> datetime:
    if not isinstance(value, str) or UTC_POLICY_TIME.fullmatch(value) is None:
        raise ValueError(f"{label} must be an RFC3339 UTC timestamp")
    try:
        parsed = datetime.fromisoformat(value[:-1] + "+00:00")
    except ValueError as error:
        raise ValueError(f"{label} must be an RFC3339 UTC timestamp") from error
    if parsed.tzinfo != timezone.utc:
        raise ValueError(f"{label} must be an RFC3339 UTC timestamp")
    return parsed


def is_supported_public_advisory_id(value: object) -> bool:
    return isinstance(value, str) and any(
        pattern.fullmatch(value) is not None for pattern in PUBLIC_ADVISORY_ID_PATTERNS
    )


def validate_local_development_risk_acceptance(
    payload: dict[str, Any], entries: list[dict[str, Any]]
) -> dict[str, Any] | None:
    schema_version = payload.get("schema_version")
    acceptance = payload.get("local_development_risk_acceptance")
    if schema_version == 3:
        return None
    if schema_version != 4:
        raise ValueError("container image policy must use schema version 3 or 4")
    if not isinstance(acceptance, dict) or set(acceptance) != RISK_ACCEPTANCE_FIELDS:
        raise ValueError("local-development risk acceptance fields differ from schema version 4")

    acceptance_id = bounded_text(acceptance.get("id"), label="risk acceptance ID", maximum=128)
    if IMAGE_ID_TOKEN.fullmatch(acceptance_id) is None:
        raise ValueError("risk acceptance ID is invalid")
    bounded_text(acceptance.get("owner"), label="risk acceptance owner", maximum=256)
    bounded_text(acceptance.get("reviewer"), label="risk acceptance reviewer", maximum=256)
    approved_at = utc_policy_time(
        acceptance.get("approved_at"), label="risk acceptance approved_at"
    )
    expires_at = utc_policy_time(acceptance.get("expires_at"), label="risk acceptance expires_at")
    if expires_at <= approved_at:
        raise ValueError("risk acceptance must expire after approval")
    if expires_at - approved_at > timedelta(days=31):
        raise ValueError("risk acceptance duration must not exceed 31 days")
    if acceptance.get("scope") != "local-development-only":
        raise ValueError("risk acceptance scope must be local-development-only")
    if acceptance.get("production_or_release_allowed") is not False:
        raise ValueError("risk acceptance must forbid production and release use")

    controls = acceptance.get("compensating_controls")
    if not isinstance(controls, list) or not controls:
        raise ValueError("risk acceptance compensating controls must be non-empty and unique")
    for index, control in enumerate(controls):
        bounded_text(control, label=f"risk acceptance compensating control {index}")
    if len(controls) != len(set(controls)):
        raise ValueError("risk acceptance compensating controls must be non-empty and unique")
    bounded_text(acceptance.get("removal_condition"), label="risk acceptance removal condition")

    inventory = {entry["id"]: entry for entry in entries}
    accepted_images = acceptance.get("images")
    if not isinstance(accepted_images, list) or not accepted_images:
        raise ValueError("risk acceptance must bind at least one external image")
    accepted_ids: set[str] = set()
    for index, accepted_image in enumerate(accepted_images):
        if (
            not isinstance(accepted_image, dict)
            or set(accepted_image) != RISK_ACCEPTANCE_IMAGE_FIELDS
        ):
            raise ValueError(f"risk acceptance image {index} fields differ from the exact schema")
        image_id = accepted_image.get("id")
        if not isinstance(image_id, str) or image_id in accepted_ids:
            raise ValueError("risk acceptance image IDs must be valid and unique")
        accepted_ids.add(image_id)
        inventory_entry = inventory.get(image_id)
        if inventory_entry is None:
            raise ValueError(f"risk acceptance image {image_id} is absent from the inventory")
        if accepted_image.get("source") != "external" or inventory_entry["source"] != "external":
            raise ValueError(f"risk acceptance image {image_id} must be external")
        if accepted_image.get("compose_reference") != inventory_entry["compose_reference"]:
            raise ValueError(f"risk acceptance image {image_id} reference is not exact")
        advisory_ids = accepted_image.get("advisory_ids")
        if (
            not isinstance(advisory_ids, list)
            or not advisory_ids
            or any(not is_supported_public_advisory_id(advisory_id) for advisory_id in advisory_ids)
            or advisory_ids != sorted(set(advisory_ids))
        ):
            raise ValueError(
                f"risk acceptance image {image_id} advisory IDs must be complete, sorted, "
                "unique public identifiers without wildcards"
            )
    return acceptance


def raw_compose_references(path: Path) -> list[str]:
    try:
        source = path.read_text(encoding="utf-8")
    except (OSError, UnicodeError) as error:
        raise ValueError(f"cannot read {path}: {error}") from error
    declarations = [match.group(1).strip() for match in IMAGE_DECLARATION.finditer(source)]
    if len(declarations) != len(ANY_IMAGE_KEY.findall(source)):
        raise ValueError("Compose image declarations must use an unquoted plain scalar")
    if not declarations:
        raise ValueError("Compose declares no images")
    return declarations


def reject_ambient_compose_overrides(path: Path) -> None:
    image_variables = {
        match.group(1)
        for reference in raw_compose_references(path)
        if (match := LOCAL_COMPOSE_SOURCE_REFERENCE.fullmatch(reference)) is not None
    }
    overrides = sorted(
        key
        for key in os.environ
        if key.startswith("COMPOSE_")
        or key in COMPOSE_NON_IMAGE_ENVIRONMENT
        or key in image_variables
        or IMAGE_ENVIRONMENT_VARIABLE.fullmatch(key) is not None
    )
    if overrides:
        raise ValueError(
            "ambient Compose image, env-file, project, profile, or source overrides "
            f"are forbidden: {', '.join(overrides)}"
        )


def render_compose(path: Path) -> dict[str, Any]:
    reject_ambient_compose_overrides(path)
    environment = {
        "COMPOSE_DISABLE_ENV_FILE": "1",
        "PATH": os.environ.get("PATH", ""),
    }
    if "HOME" in os.environ:
        environment["HOME"] = os.environ["HOME"]
    try:
        completed = subprocess.run(
            [
                "docker",
                "compose",
                "--env-file",
                "/dev/null",
                "--project-name",
                RENDER_PROJECT,
                "--profile",
                "*",
                "--project-directory",
                str(path.parent),
                "--file",
                str(path),
                "config",
                "--format",
                "json",
            ],
            check=False,
            capture_output=True,
            text=True,
            env=environment,
        )
    except OSError as error:
        raise ValueError(f"cannot execute canonical Docker Compose renderer: {error}") from error
    if completed.returncode != 0:
        detail = completed.stderr.strip() or completed.stdout.strip() or "unknown error"
        raise ValueError(f"canonical Docker Compose rendering failed: {detail}")
    try:
        model = json.loads(completed.stdout)
    except json.JSONDecodeError as error:
        raise ValueError(
            f"canonical Docker Compose renderer returned invalid JSON: {error}"
        ) from error
    if not isinstance(model, dict):
        raise ValueError("canonical Docker Compose model is not an object")
    return model


def normalized_repository_path(
    value: Path,
    *,
    root: Path,
    label: str,
    require_file: bool = False,
    require_directory: bool = False,
) -> str:
    resolved_root = root.resolve()
    resolved = value.resolve()
    try:
        relative = resolved.relative_to(resolved_root)
    except ValueError as error:
        raise ValueError(f"{label} escapes the repository") from error
    if require_file and not resolved.is_file():
        raise ValueError(f"{label} does not identify a file")
    if require_directory and not resolved.is_dir():
        raise ValueError(f"{label} does not identify a directory")
    normalized = relative.as_posix()
    return normalized if normalized else "."


def rendered_image_inventory(compose_path: Path, root: Path) -> dict[str, dict[str, Any]]:
    model = render_compose(compose_path)
    services = model.get("services")
    if not isinstance(services, dict) or not services:
        raise ValueError("rendered Compose model has no services")

    images: dict[str, dict[str, Any]] = {}
    for service_name, service in services.items():
        if not isinstance(service_name, str) or not SERVICE_TOKEN.fullmatch(service_name):
            raise ValueError("rendered Compose model contains an invalid service name")
        if not isinstance(service, dict):
            raise ValueError(f"rendered Compose service {service_name} is not an object")
        reference = service.get("image")
        if not isinstance(reference, str) or not reference:
            raise ValueError(f"rendered Compose service {service_name} has no image")

        build = service.get("build")
        if build is None:
            identity: dict[str, Any] = {
                "source": "external",
                "build_context": None,
                "dockerfile": None,
            }
        else:
            if not isinstance(build, dict):
                raise ValueError(f"rendered Compose service {service_name} build is not an object")
            unsupported_build_fields = sorted(set(build) - {"context", "dockerfile"})
            if unsupported_build_fields:
                raise ValueError(
                    f"rendered Compose repository service {service_name} has unsupported build "
                    f"fields: {unsupported_build_fields}"
                )
            context_value = build.get("context")
            dockerfile_value = build.get("dockerfile")
            if not isinstance(context_value, str) or not context_value:
                raise ValueError(
                    f"rendered Compose repository service {service_name} has no build context"
                )
            if not isinstance(dockerfile_value, str) or not dockerfile_value:
                raise ValueError(
                    f"rendered Compose repository service {service_name} has no Dockerfile"
                )
            context_path = Path(context_value)
            if not context_path.is_absolute():
                raise ValueError(
                    f"rendered Compose repository service {service_name} context is not absolute"
                )
            dockerfile_path = Path(dockerfile_value)
            if not dockerfile_path.is_absolute():
                dockerfile_path = context_path / dockerfile_path
            identity = {
                "source": "repository-build",
                "build_context": normalized_repository_path(
                    context_path,
                    root=root,
                    label=f"rendered Compose service {service_name} build context",
                    require_directory=True,
                ),
                "dockerfile": normalized_repository_path(
                    dockerfile_path,
                    root=root,
                    label=f"rendered Compose service {service_name} Dockerfile",
                    require_file=True,
                ),
            }

        current = images.get(reference)
        if current is None:
            images[reference] = {**identity, "services": [service_name]}
            continue
        if any(current[key] != identity[key] for key in ("source", "build_context", "dockerfile")):
            raise ValueError(
                f"rendered Compose services reuse image {reference} with different build identities"
            )
        current["services"].append(service_name)

    for image in images.values():
        image["services"].sort()
    return images


def inventory_entries(policy_path: Path, compose_path: Path, root: Path) -> list[dict[str, Any]]:
    payload = load_json(policy_path)
    if not isinstance(payload, dict) or payload.get("schema_version") not in (3, 4):
        raise ValueError("container image policy must use schema version 3 or 4")
    raw_entries = payload.get("image_inventory")
    if not isinstance(raw_entries, list) or not raw_entries:
        raise ValueError("container image policy has no image inventory")

    entries: list[dict[str, Any]] = []
    ids: set[str] = set()
    references: set[str] = set()
    source_references: set[str] = set()
    policy_services: set[str] = set()
    for index, raw_entry in enumerate(raw_entries):
        if not isinstance(raw_entry, dict):
            raise ValueError(f"image inventory entry {index} is not an object")
        entry = dict(raw_entry)
        image_id = entry.get("id")
        source = entry.get("source")
        reference = entry.get("compose_reference")
        source_reference = entry.get("compose_source_reference")
        services = entry.get("services")
        if not isinstance(image_id, str) or not IMAGE_ID_TOKEN.fullmatch(image_id):
            raise ValueError(f"image inventory entry {index} has an invalid ID")
        if image_id in ids:
            raise ValueError(f"image inventory contains duplicate ID {image_id}")
        ids.add(image_id)
        if not isinstance(reference, str) or not reference:
            raise ValueError(f"image inventory entry {image_id} has no Compose reference")
        if reference in references:
            raise ValueError(f"image inventory contains duplicate reference {reference}")
        references.add(reference)
        if not isinstance(source_reference, str) or not source_reference:
            raise ValueError(f"image inventory entry {image_id} has no source reference")
        if source_reference in source_references:
            raise ValueError(
                f"image inventory contains duplicate source reference {source_reference}"
            )
        source_references.add(source_reference)
        if (
            not isinstance(services, list)
            or not services
            or any(
                not isinstance(service, str) or not SERVICE_TOKEN.fullmatch(service)
                for service in services
            )
            or services != sorted(set(services))
        ):
            raise ValueError(f"image inventory entry {image_id} has invalid services")
        duplicate_services = policy_services.intersection(services)
        if duplicate_services:
            raise ValueError(
                f"image inventory assigns services more than once: {sorted(duplicate_services)}"
            )
        policy_services.update(services)

        if source == "repository-build":
            expected_keys = {
                "id",
                "source",
                "compose_reference",
                "compose_source_reference",
                "services",
                "dockerfile",
                "build_context",
                "runtime_profile",
            }
            if set(entry) != expected_keys:
                raise ValueError(
                    f"repository image {image_id} fields differ from the exact policy schema"
                )
            source_match = LOCAL_COMPOSE_SOURCE_REFERENCE.fullmatch(source_reference)
            if source_match is None or source_match.group(2) != reference:
                raise ValueError(
                    f"repository image {image_id} source and rendered references differ"
                )
            if not LOCAL_RENDERED_REFERENCE.fullmatch(reference):
                raise ValueError(f"repository image {image_id} has an invalid rendered reference")
            for field in ("dockerfile", "build_context", "runtime_profile"):
                if not isinstance(entry.get(field), str) or not entry[field]:
                    raise ValueError(f"repository image {image_id} has no {field}")
                if any(character in entry[field] for character in "\t\r\n\0"):
                    raise ValueError(f"repository image {image_id} has unsafe {field}")
            normalized_repository_path(
                root / entry["dockerfile"],
                root=root,
                label=f"repository image {image_id} Dockerfile",
                require_file=True,
            )
            normalized_repository_path(
                root / entry["build_context"],
                root=root,
                label=f"repository image {image_id} build context",
                require_directory=True,
            )
        elif source == "external":
            if set(entry) != {
                "id",
                "source",
                "compose_reference",
                "compose_source_reference",
                "services",
            }:
                raise ValueError(
                    f"external image {image_id} fields differ from the exact policy schema"
                )
            if source_reference != reference:
                raise ValueError(f"external image {image_id} source reference is not exact")
            if not EXTERNAL_REFERENCE.fullmatch(reference):
                raise ValueError(
                    f"external image {image_id} is not an exact Docker Hub tag and digest"
                )
        else:
            raise ValueError(f"image inventory entry {image_id} has unsupported source {source!r}")
        entries.append(entry)

    validate_local_development_risk_acceptance(payload, entries)

    raw_compose_set = set(raw_compose_references(compose_path))
    if source_references != raw_compose_set:
        missing = sorted(raw_compose_set - source_references)
        stale = sorted(source_references - raw_compose_set)
        raise ValueError(
            "raw Compose image inventory drift: "
            f"missing_from_policy={missing}, absent_from_compose={stale}"
        )

    rendered = rendered_image_inventory(compose_path, root)
    rendered_references = set(rendered)
    if references != rendered_references:
        missing = sorted(rendered_references - references)
        stale = sorted(references - rendered_references)
        raise ValueError(
            "rendered Compose image inventory drift: "
            f"missing_from_policy={missing}, absent_from_compose={stale}"
        )
    for entry in entries:
        image_id = entry["id"]
        actual = rendered[entry["compose_reference"]]
        if entry["source"] != actual["source"]:
            raise ValueError(
                f"Compose/policy repository-external classification mismatch for {image_id}"
            )
        if entry["services"] != actual["services"]:
            raise ValueError(f"Compose/policy service reuse mismatch for {image_id}")
        if entry["source"] == "repository-build":
            if entry["build_context"] != actual["build_context"]:
                raise ValueError(f"Compose/policy build context mismatch for {image_id}")
            if entry["dockerfile"] != actual["dockerfile"]:
                raise ValueError(f"Compose/policy Dockerfile mismatch for {image_id}")
            runtime_identity = (
                actual["build_context"],
                actual["dockerfile"],
                tuple(actual["services"]),
            )
            expected_profile = REPOSITORY_RUNTIME_PROFILES.get(runtime_identity)
            if expected_profile is None:
                raise ValueError(
                    f"repository image {image_id} has no independently bound runtime profile"
                )
            if entry["runtime_profile"] != expected_profile:
                raise ValueError(
                    f"repository image {image_id} runtime profile must be {expected_profile}"
                )
    return entries


def local_development_risk_acceptance(
    policy_path: Path,
    compose_path: Path = DEFAULT_COMPOSE,
    root: Path = ROOT,
) -> dict[str, Any] | None:
    payload = load_json(policy_path)
    if not isinstance(payload, dict):
        raise ValueError("container image policy is not an object")
    if payload.get("schema_version") == 3:
        return validate_local_development_risk_acceptance(payload, [])
    entries = inventory_entries(policy_path.resolve(), compose_path.resolve(), root.resolve())
    return validate_local_development_risk_acceptance(payload, entries)


def canonical_repository(value: str) -> str:
    if "/" not in value:
        return f"docker.io/library/{value}"
    first = value.split("/", 1)[0]
    if "." not in first and ":" not in first and first != "localhost":
        return f"docker.io/{value}"
    return value


def external_reference_parts(reference: str) -> tuple[str, str]:
    if not EXTERNAL_REFERENCE.fullmatch(reference):
        raise ValueError("external image reference is not an exact Docker Hub tag and digest")
    tagged_repository, digest = reference.rsplit("@", 1)
    last_slash = tagged_repository.rfind("/")
    last_colon = tagged_repository.rfind(":")
    repository = tagged_repository[:last_colon] if last_colon > last_slash else tagged_repository
    return canonical_repository(repository), digest


def inspect_image(payload: object) -> dict[str, Any]:
    if not isinstance(payload, list) or len(payload) != 1 or not isinstance(payload[0], dict):
        raise ValueError("Docker inspect output must contain exactly one image object")
    image: dict[str, Any] = payload[0]
    image_id = image.get("Id")
    if not isinstance(image_id, str) or not IMAGE_ID.fullmatch(image_id):
        raise ValueError("Docker inspect output has no immutable image ID")
    return image


def inspect_image_id(payload: object) -> str:
    return str(inspect_image(payload)["Id"])


def verify_inspect(reference: str, payload: object) -> str:
    expected_repository, expected_digest = external_reference_parts(reference)
    image = inspect_image(payload)
    image_id = str(image["Id"])
    repo_digests = image.get("RepoDigests")
    if not isinstance(repo_digests, list) or not repo_digests:
        raise ValueError("Docker inspect output has no repository digests")
    normalized: set[tuple[str, str]] = set()
    for value in repo_digests:
        if not isinstance(value, str) or "@" not in value:
            raise ValueError("Docker inspect output contains a malformed repository digest")
        repository, digest = value.rsplit("@", 1)
        if not IMAGE_ID.fullmatch(digest):
            raise ValueError("Docker inspect output contains a malformed digest")
        normalized.add((canonical_repository(repository), digest))
    if (expected_repository, expected_digest) not in normalized:
        raise ValueError("pulled image does not expose the policy-bound repository digest")
    return image_id


def emit_tsv(entries: list[dict[str, Any]]) -> None:
    for entry in entries:
        print(
            "\t".join(
                (
                    entry["id"],
                    entry["source"],
                    entry["compose_reference"],
                    entry.get("dockerfile", "-"),
                    entry.get("build_context", "-"),
                    entry.get("runtime_profile", "-"),
                )
            )
        )


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--policy", type=Path, default=DEFAULT_POLICY)
    parser.add_argument("--compose", type=Path, default=DEFAULT_COMPOSE)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--emit-tsv", action="store_true")
    parser.add_argument("--emit-inspect-image-id", action="store_true")
    parser.add_argument("--verify-inspect", metavar="REFERENCE")
    arguments = parser.parse_args()
    try:
        inspect_modes = int(arguments.emit_inspect_image_id) + int(
            arguments.verify_inspect is not None
        )
        if inspect_modes:
            if arguments.emit_tsv or inspect_modes != 1:
                raise ValueError("Docker inspect modes and --emit-tsv are mutually exclusive")
            payload = json.load(sys.stdin)
            image_id = (
                inspect_image_id(payload)
                if arguments.emit_inspect_image_id
                else verify_inspect(str(arguments.verify_inspect), payload)
            )
            print(image_id)
            return 0
        entries = inventory_entries(
            arguments.policy.resolve(),
            arguments.compose.resolve(),
            arguments.root.resolve(),
        )
    except (OSError, UnicodeError, json.JSONDecodeError, ValueError) as error:
        print(f"Container image inventory failed closed: {error}", file=sys.stderr)
        return 1
    if arguments.emit_tsv:
        emit_tsv(entries)
    else:
        external_count = sum(entry["source"] == "external" for entry in entries)
        service_count = sum(len(entry["services"]) for entry in entries)
        print(
            f"Rendered Compose image inventory validated: {len(entries)} unique images across "
            f"{service_count} services ({len(entries) - external_count} repository builds, "
            f"{external_count} external)."
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
