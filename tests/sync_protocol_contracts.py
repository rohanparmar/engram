#!/usr/bin/env python3
"""Deterministic reference checks for language-neutral Draft sync fixtures."""

from __future__ import annotations

import hashlib
import json
from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[1]
FIXTURE_DIR = ROOT / "tests/fixtures/sync"
PROFILE = "engram-sync-conformance-draft-1"
STABILITY = "DRAFT_NOT_RELEASED"
MAX_U64 = (1 << 64) - 1
SEMVER = re.compile(
    r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)"
    r"(?:-((?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)"
    r"(?:\.(?:0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*))*))?"
    r"(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$"
)


def load_fixture(name: str) -> dict[str, object]:
    fixture = json.loads((FIXTURE_DIR / name).read_text())
    if fixture.get("profile") != PROFILE or fixture.get("stability") != STABILITY:
        raise AssertionError(f"fixture {name} is not bound to the Draft profile")
    return fixture


def verify_manifest() -> None:
    manifest = FIXTURE_DIR / "manifest.sha256"
    if manifest.is_symlink() or not manifest.is_file():
        raise AssertionError("sync fixture manifest must be a regular file")
    entries: list[tuple[str, str]] = []
    for line in manifest.read_text().splitlines():
        match = re.fullmatch(r"([0-9a-f]{64})  ([a-z0-9_]+\.json)", line)
        if match is None:
            raise AssertionError("sync fixture manifest has an invalid line")
        entries.append((match.group(1), match.group(2)))
    names = [name for _, name in entries]
    actual_names = sorted(path.name for path in FIXTURE_DIR.glob("*.json"))
    if names != actual_names or len(names) != len(set(names)):
        raise AssertionError("sync fixture manifest is incomplete, duplicated, or unsorted")
    for expected_digest, name in entries:
        path = FIXTURE_DIR / name
        if path.is_symlink() or not path.is_file():
            raise AssertionError(f"sync fixture must be a regular file: {name}")
        actual_digest = hashlib.sha256(path.read_bytes()).hexdigest()
        if actual_digest != expected_digest:
            raise AssertionError(f"sync fixture digest mismatch: {name}")


def semver_key(version: str) -> tuple[object, ...]:
    match = SEMVER.fullmatch(version)
    if match is None or len(version) > 128 or not version.isascii():
        raise AssertionError(f"invalid canonical SemVer: {version!r}")
    if "+" in version:
        raise AssertionError("Draft protocol versions forbid build metadata")
    major, minor, patch = (int(value) for value in match.group(1, 2, 3))
    if max(major, minor, patch) > MAX_U64:
        raise AssertionError("SemVer core components must fit unsigned 64-bit integers")
    prerelease = match.group(4)
    if prerelease is None:
        prerelease_key: tuple[object, ...] = (1,)
    else:
        identifiers = tuple(
            (0, int(identifier)) if identifier.isdigit() else (1, identifier)
            for identifier in prerelease.split(".")
        )
        prerelease_key = (0, identifiers)
    return major, minor, patch, prerelease_key


def negotiate(fixture: dict[str, object], scenario: dict[str, object]) -> dict[str, object]:
    compatible_major = fixture["local_compatible_major"]
    local_supported = fixture["local_supported"]
    peer_offered = scenario["peer_offered"]
    if not isinstance(compatible_major, int) or isinstance(compatible_major, bool):
        raise AssertionError("compatible major must be an integer")
    if not isinstance(local_supported, list) or not isinstance(peer_offered, list):
        raise AssertionError("version offers must be lists")
    if len(local_supported) > 32 or len(peer_offered) > 32:
        raise AssertionError("version offers must contain at most 32 entries")
    local_values = [require_string(version) for version in local_supported]
    peer_values = [require_string(version) for version in peer_offered]
    if not local_values or not peer_values:
        return {
            "selected": None,
            "terminal": True,
            "hello_ack": False,
            "error_code": "ENGRAM_ERROR_CODE_INVALID_ARGUMENT",
        }
    try:
        for version in [*local_values, *peer_values]:
            semver_key(version)
    except AssertionError:
        return {
            "selected": None,
            "terminal": True,
            "hello_ack": False,
            "error_code": "ENGRAM_ERROR_CODE_INVALID_ARGUMENT",
        }
    if len(local_values) != len(set(local_values)) or len(peer_values) != len(set(peer_values)):
        return {
            "selected": None,
            "terminal": True,
            "hello_ack": False,
            "error_code": "ENGRAM_ERROR_CODE_INVALID_ARGUMENT",
        }
    local_versions = set(local_values)
    peer_versions = set(peer_values)
    common = [
        version
        for version in local_versions & peer_versions
        if semver_key(version)[0] == compatible_major
    ]
    if not common:
        return {
            "selected": None,
            "terminal": True,
            "hello_ack": False,
            "error_code": "ENGRAM_ERROR_CODE_PROTOCOL_VERSION_MISMATCH",
        }
    selected = max(common, key=semver_key)
    return {
        "selected": selected,
        "terminal": False,
        "hello_ack": True,
        "error_code": None,
    }


def require_string(value: object) -> str:
    if not isinstance(value, str) or not value or len(value) > 128 or not value.isascii():
        raise AssertionError("fixture string must be bounded non-empty ASCII")
    return value


def require_u64(value: object) -> int:
    if not isinstance(value, int) or isinstance(value, bool) or not 0 <= value <= MAX_U64:
        raise AssertionError("source sequence must be a uint64")
    return value


def resume(scenario: dict[str, object]) -> dict[str, object]:
    acknowledged = scenario["last_acknowledged_source_sequence"]
    if acknowledged is None:
        return {
            "has_acknowledged_sequence": False,
            "next_required_source_sequence": 0,
        }
    sequence = require_u64(acknowledged)
    if sequence == MAX_U64:
        raise AssertionError("an acknowledged maximum sequence has no successor")
    return {
        "has_acknowledged_sequence": True,
        "next_required_source_sequence": sequence + 1,
    }


def apply_event_batch(
    next_required: object,
    durable: dict[int, str],
    batch: object,
) -> dict[str, object]:
    cursor = require_u64(next_required)
    if not isinstance(batch, list):
        raise AssertionError("event batch must be a list")
    updated = dict(durable)
    for item in batch:
        if not isinstance(item, dict):
            raise AssertionError("event result must be an object")
        sequence = require_u64(item["source_sequence"])
        event_hex = require_string(item["event_bytes_hex"])
        expected_digest = require_string(item["event_sha256"])
        try:
            event_bytes = bytes.fromhex(event_hex)
        except ValueError as error:
            raise AssertionError("event bytes must use canonical hexadecimal") from error
        if event_bytes.hex() != event_hex:
            raise AssertionError("event bytes must use lowercase canonical hexadecimal")
        digest = hashlib.sha256(event_bytes).hexdigest()
        if digest != expected_digest:
            raise AssertionError("event digest does not bind the exact event bytes")
        status = require_string(item["status"])
        hub_durable = item["hub_durable"]
        hub_receipt_id = item["hub_receipt_id"]
        if not isinstance(hub_durable, bool):
            raise AssertionError("Hub durability must be Boolean")
        if status == "RETRYABLE_ERROR":
            if hub_durable or hub_receipt_id is not None:
                raise AssertionError("a retryable result cannot carry Hub durability")
            continue
        if status not in {"ACCEPTED", "DUPLICATE"} or not hub_durable:
            raise AssertionError("only Hub-durable accepted or duplicate results are checkpoints")
        require_string(hub_receipt_id)
        existing = updated.get(sequence)
        if status == "DUPLICATE" and existing != digest:
            raise AssertionError("duplicate status requires the exact durable event digest")
        if existing is not None and existing != digest:
            raise AssertionError("one source sequence cannot identify different event bytes")
        updated[sequence] = digest
    while cursor in updated:
        if cursor == MAX_U64:
            raise AssertionError("cursor cannot advance beyond uint64")
        cursor += 1
    return {"next_required_source_sequence": cursor, "durable": updated}


def project_event_state(state: dict[str, object]) -> dict[str, object]:
    durable = state["durable"]
    if not isinstance(durable, dict):
        raise AssertionError("durable state must be a map")
    return {
        "next_required_source_sequence": state["next_required_source_sequence"],
        "durable_sequences": sorted(durable),
    }


def project_retry_state(state: dict[str, object], retry_batch: object) -> dict[str, object]:
    projection = project_event_state(state)
    if not isinstance(retry_batch, list):
        raise AssertionError("retry batch must be a list")
    duplicates = [item for item in retry_batch if item.get("status") == "DUPLICATE"]
    if len(duplicates) != 1:
        raise AssertionError("the retry fixture must contain one exact duplicate")
    duplicate = duplicates[0]
    projection.update(
        {
            "exact_replay_sequence": duplicate["source_sequence"],
            "exact_replay_status": duplicate["status"],
        }
    )
    return projection


def apply_operation(
    journal: dict[str, tuple[str, str]], step: dict[str, object]
) -> dict[str, object]:
    operation_id = require_string(step["operation_id"])
    request_hex = require_string(step["request_bytes_hex"])
    expected_digest = require_string(step["request_sha256"])
    try:
        request_bytes = bytes.fromhex(request_hex)
    except ValueError as error:
        raise AssertionError("operation bytes must use canonical hexadecimal") from error
    if request_bytes.hex() != request_hex:
        raise AssertionError("operation bytes must use lowercase canonical hexadecimal")
    digest = hashlib.sha256(request_bytes).hexdigest()
    if digest != expected_digest:
        raise AssertionError("operation digest does not bind the exact request bytes")
    existing = journal.get(operation_id)
    if existing is None:
        journal[operation_id] = (digest, "APPLIED")
        return {"outcome": "APPLIED", "idempotent_replay": False, "error_code": None}
    if existing[0] == digest:
        return {
            "outcome": existing[1],
            "idempotent_replay": True,
            "error_code": None,
        }
    return {
        "outcome": "CONFLICT",
        "idempotent_replay": False,
        "error_code": "ENGRAM_ERROR_CODE_HASH_MISMATCH",
    }


def apply_evidence_milestone(
    state: dict[str, object], step: dict[str, object]
) -> dict[str, object]:
    updated = dict(state)
    action = require_string(step["action"])
    if action == "UPLOAD_COMPLETED":
        ticket_id = require_string(step["ticket_id"])
        object_version = require_string(step["object_version"])
        updated["upload_completed"] = True
        updated["upload_ticket_id"] = ticket_id
        updated["upload_object_version"] = object_version
    elif action == "HUB_DURABILITY_ACKNOWLEDGED":
        receipt_id = require_string(step["receipt_id"])
        updated["hub_durable"] = True
        updated["hub_receipt_id"] = receipt_id
    else:
        raise AssertionError(f"unknown Evidence milestone: {action}")
    return updated


def project_evidence_state(state: dict[str, object]) -> dict[str, object]:
    return {
        "upload_completed": state["upload_completed"],
        "hub_durable": state["hub_durable"],
        "reclaimable": False,
    }


def apply_package_update(current: object, candidate: object) -> dict[str, object]:
    if not isinstance(current, dict) or not isinstance(candidate, dict):
        raise AssertionError("package state must be an object")
    verified = (
        candidate.get("signature_verified") is True
        and candidate.get("content_digest_verified") is True
    )
    if not verified:
        return {
            "applied": False,
            "status": "REJECTED",
            "current": current,
            "error_code": "ENGRAM_ERROR_CODE_UNAUTHENTICATED",
        }
    return {
        "applied": False,
        "status": "STAGED",
        "current": current,
        "error_code": None,
    }


def apply_backpressure(updates: object) -> dict[str, object]:
    if not isinstance(updates, list) or not updates:
        raise AssertionError("backpressure updates must be a non-empty list")
    by_revision: dict[int, dict[str, object]] = {}
    effective: dict[str, object] | None = None
    for update in updates:
        if not isinstance(update, dict):
            raise AssertionError("backpressure update must be an object")
        revision = require_u64(update["revision"])
        previous = by_revision.get(revision)
        if previous is not None and previous != update:
            raise AssertionError("one backpressure revision cannot carry different directives")
        by_revision[revision] = update
        if effective is None or revision > require_u64(effective["revision"]):
            effective = update
    if effective is None:
        raise AssertionError("backpressure fixture has no effective update")
    effective_revision = require_u64(effective["revision"])
    return {
        "effective_revision": effective_revision,
        "effective_directive": effective["directive"],
        "reclaim_authorized": False,
        "superseded_revisions": sorted(
            revision for revision in by_revision if revision != effective_revision
        ),
    }


class SyncProtocolContractsTest(unittest.TestCase):
    def test_fixture_manifest_binds_the_exact_scenario_set(self) -> None:
        verify_manifest()

    def test_highest_exact_common_version_and_incompatible_major(self) -> None:
        fixture = load_fixture("version_negotiation.json")
        for scenario in fixture["scenarios"]:
            self.assertEqual(negotiate(fixture, scenario), scenario["expected"])

    def test_absent_cursor_is_distinct_from_acknowledged_zero(self) -> None:
        fixture = load_fixture("cursor_resume.json")
        for scenario in fixture["scenarios"]:
            self.assertEqual(resume(scenario), scenario["expected"])

    def test_partial_batch_and_exact_duplicate_retry_advance_contiguously(self) -> None:
        fixture = load_fixture("partial_batch.json")
        state = apply_event_batch(
            fixture["initial_next_required_source_sequence"],
            {},
            fixture["first_batch"],
        )
        self.assertEqual(project_event_state(state), fixture["expected_after_first_batch"])
        state = apply_event_batch(
            state["next_required_source_sequence"], state["durable"], fixture["retry_batch"]
        )
        self.assertEqual(
            project_retry_state(state, fixture["retry_batch"]), fixture["expected_after_retry"]
        )

    def test_operation_id_replay_requires_the_same_digest(self) -> None:
        fixture = load_fixture("operation_idempotency.json")
        journal: dict[str, tuple[str, str]] = {}
        for step in fixture["steps"]:
            self.assertEqual(apply_operation(journal, step), step["expected"])

    def test_upload_completion_is_not_hub_durability(self) -> None:
        fixture = load_fixture("evidence_milestones.json")
        state = {"upload_completed": False, "hub_durable": False}
        for step in fixture["steps"]:
            state = apply_evidence_milestone(state, step)
            self.assertEqual(project_evidence_state(state), step["expected"])

    def test_failed_package_verification_preserves_current(self) -> None:
        fixture = load_fixture("package_update.json")
        self.assertEqual(
            apply_package_update(fixture["current"], fixture["candidate"]),
            fixture["expected"],
        )
        self.assertEqual(
            apply_package_update(fixture["current"], fixture["verified_candidate"]),
            fixture["expected_verified"],
        )

    def test_backpressure_revision_is_monotonic_and_never_authorizes_reclaim(self) -> None:
        fixture = load_fixture("backpressure.json")
        self.assertEqual(apply_backpressure(fixture["updates"]), fixture["expected"])


if __name__ == "__main__":
    unittest.main()
