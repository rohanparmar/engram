#!/usr/bin/env python3
"""Validate the complete Compose image inventory and pulled external references."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import sys
from typing import Any


ROOT = Path(__file__).resolve().parents[1]
DEFAULT_POLICY = ROOT / "config/container-vulnerability-policy.json"
DEFAULT_COMPOSE = ROOT / "deploy/compose/docker-compose.yml"
IMAGE_DECLARATION = re.compile(r"^ +image: +([^#\n]+?) *$", re.MULTILINE)
ANY_IMAGE_KEY = re.compile(r"^[ \t]*image[ \t]*:", re.MULTILINE)
IMAGE_ID = re.compile(r"sha256:[0-9a-f]{64}")
EXTERNAL_REFERENCE = re.compile(
    r"docker[.]io/[a-z0-9]+(?:[._-][a-z0-9]+|/[a-z0-9]+(?:[._-][a-z0-9]+)*)*"
    r":[A-Za-z0-9_][A-Za-z0-9_.-]{0,127}@sha256:[0-9a-f]{64}"
)
LOCAL_COMPOSE_REFERENCE = re.compile(r"[$][{]ENGRAM_[A-Z0-9_]+:-[a-z0-9][a-z0-9./:_-]*[}]")
IMAGE_ID_TOKEN = re.compile(r"[a-z0-9]+(?:-[a-z0-9]+)*")


def load_json(path: Path) -> object:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as error:
        raise ValueError(f"cannot read {path}: {error}") from error


def compose_references(path: Path) -> list[str]:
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


def inventory_entries(policy_path: Path, compose_path: Path, root: Path) -> list[dict[str, str]]:
    payload = load_json(policy_path)
    if not isinstance(payload, dict) or payload.get("schema_version") != 2:
        raise ValueError("container image policy must use schema version 2")
    raw_entries = payload.get("image_inventory")
    if not isinstance(raw_entries, list) or not raw_entries:
        raise ValueError("container image policy has no image inventory")

    entries: list[dict[str, str]] = []
    ids: set[str] = set()
    references: set[str] = set()
    for index, raw_entry in enumerate(raw_entries):
        if not isinstance(raw_entry, dict):
            raise ValueError(f"image inventory entry {index} is not an object")
        entry = {str(key): value for key, value in raw_entry.items()}
        image_id = entry.get("id")
        source = entry.get("source")
        reference = entry.get("compose_reference")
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

        if source == "repository-build":
            expected_keys = {
                "id",
                "source",
                "compose_reference",
                "dockerfile",
                "build_context",
                "runtime_profile",
            }
            if set(entry) != expected_keys:
                raise ValueError(
                    f"repository image {image_id} fields differ from the exact policy schema"
                )
            if not LOCAL_COMPOSE_REFERENCE.fullmatch(reference):
                raise ValueError(f"repository image {image_id} has an invalid Compose reference")
            for field in ("dockerfile", "build_context", "runtime_profile"):
                if not isinstance(entry.get(field), str) or not entry[field]:
                    raise ValueError(f"repository image {image_id} has no {field}")
                if any(character in entry[field] for character in "\t\r\n\0"):
                    raise ValueError(f"repository image {image_id} has unsafe {field}")
            dockerfile = (root / entry["dockerfile"]).resolve()
            build_context = (root / entry["build_context"]).resolve()
            try:
                dockerfile.relative_to(root.resolve())
                build_context.relative_to(root.resolve())
            except ValueError as error:
                raise ValueError(f"repository image {image_id} escapes the repository") from error
            if not dockerfile.is_file():
                raise ValueError(f"repository image {image_id} Dockerfile does not exist")
            if not build_context.is_dir():
                raise ValueError(f"repository image {image_id} build context does not exist")
        elif source == "external":
            if set(entry) != {"id", "source", "compose_reference"}:
                raise ValueError(
                    f"external image {image_id} fields differ from the exact policy schema"
                )
            if not EXTERNAL_REFERENCE.fullmatch(reference):
                raise ValueError(
                    f"external image {image_id} is not an exact Docker Hub tag and digest"
                )
        else:
            raise ValueError(f"image inventory entry {image_id} has unsupported source {source!r}")
        entries.append(entry)  # type: ignore[arg-type]

    compose_set = set(compose_references(compose_path))
    if references != compose_set:
        missing = sorted(compose_set - references)
        stale = sorted(references - compose_set)
        raise ValueError(
            "Compose image inventory drift: "
            f"missing_from_policy={missing}, absent_from_compose={stale}"
        )
    return entries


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


def verify_inspect(reference: str, payload: object) -> str:
    expected_repository, expected_digest = external_reference_parts(reference)
    if not isinstance(payload, list) or len(payload) != 1 or not isinstance(payload[0], dict):
        raise ValueError("Docker inspect output must contain exactly one image object")
    image: dict[str, Any] = payload[0]
    image_id = image.get("Id")
    if not isinstance(image_id, str) or not IMAGE_ID.fullmatch(image_id):
        raise ValueError("Docker inspect output has no immutable image ID")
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


def emit_tsv(entries: list[dict[str, str]]) -> None:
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
    parser.add_argument("--verify-inspect", metavar="REFERENCE")
    arguments = parser.parse_args()
    try:
        if arguments.verify_inspect is not None:
            if arguments.emit_tsv:
                raise ValueError("--emit-tsv and --verify-inspect are mutually exclusive")
            image_id = verify_inspect(arguments.verify_inspect, json.load(sys.stdin))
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
        print(
            f"Container image inventory validated: {len(entries)} unique images "
            f"({len(entries) - external_count} repository builds, {external_count} external)."
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
