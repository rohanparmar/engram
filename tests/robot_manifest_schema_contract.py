#!/usr/bin/env python3
"""Static M3-007A/B registry, history, invalidation, and Inspector checks."""

from __future__ import annotations

import copy
import hashlib
import json
import re
import subprocess
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
MIGRATION = ROOT / "db/migrations/0020_robot_manifests.sql"
MANIFEST = ROOT / "db/migrations/manifest.sha256"
OPENAPI = ROOT / "api/openapi.yaml"
UINT64_MAX = "18446744073709551615"
UINT64_OVERFLOW = "18446744073709551616"
PROJECTION_OMISSIONS = [
    "SOFTWARE_VERSIONS",
    "SENSOR_LIMITS",
    "EFFECTOR_LIMITS",
    "PAYLOAD_AND_REACH_LIMITS",
    "SKILL_PROCEDURE_IDS",
    "FRAME_TRANSFORM_VALUES",
    "SIGNATURE_CERTIFICATE_AND_EVIDENCE_BYTES",
]


def require(source: str, fragment: str, label: str) -> None:
    if fragment not in source:
        raise SystemExit(f"missing {label}: {fragment}")


class SchemaValidationError(ValueError):
    """Representative response does not satisfy the local OpenAPI schema."""


def parse_openapi(source: str) -> dict:
    """Prefer locked PyYAML and retain a dependency-free-gate Ruby fallback."""
    try:
        import yaml  # type: ignore[import-not-found]
    except ImportError:
        completed = subprocess.run(
            [
                "ruby",
                "-rjson",
                "-ryaml",
                "-e",
                ("puts JSON.generate(YAML.safe_load(File.read(ARGV.fetch(0)), aliases: true))"),
                str(OPENAPI),
            ],
            check=False,
            capture_output=True,
            text=True,
        )
        if completed.returncode != 0:
            raise SystemExit(f"OpenAPI YAML parsing failed: {completed.stderr.strip()}")
        return json.loads(completed.stdout)
    return yaml.safe_load(source)


def schema_type_matches(value: object, expected: str) -> bool:
    return {
        "array": lambda: isinstance(value, list),
        "boolean": lambda: isinstance(value, bool),
        "integer": lambda: isinstance(value, int) and not isinstance(value, bool),
        "null": lambda: value is None,
        "object": lambda: isinstance(value, dict),
        "string": lambda: isinstance(value, str),
    }[expected]()


def resolve_local_ref(document: dict, reference: str) -> dict:
    if not reference.startswith("#/"):
        raise SchemaValidationError(f"unsupported non-local schema reference: {reference}")
    resolved: object = document
    for token in reference[2:].split("/"):
        if not isinstance(resolved, dict) or token not in resolved:
            raise SchemaValidationError(f"unresolved schema reference: {reference}")
        resolved = resolved[token]
    if not isinstance(resolved, dict):
        raise SchemaValidationError(f"schema reference is not an object: {reference}")
    return resolved


def validate_schema(value: object, schema: object, document: dict, path: str = "$") -> set[str]:
    """Validate the 2020-12 keywords used by the two Robot Inspector envelopes."""
    if schema is True:
        return set()
    if schema is False:
        raise SchemaValidationError(f"{path} is rejected by a false schema")
    if not isinstance(schema, dict):
        raise SchemaValidationError(f"{path} schema is not an object")

    evaluated: set[str] = set()
    if "$ref" in schema:
        evaluated |= validate_schema(
            value, resolve_local_ref(document, schema["$ref"]), document, path
        )

    expected_types = schema.get("type")
    if expected_types is not None:
        if isinstance(expected_types, str):
            expected_types = [expected_types]
        if not any(schema_type_matches(value, expected) for expected in expected_types):
            raise SchemaValidationError(f"{path} has the wrong type")
    if "const" in schema and value != schema["const"]:
        raise SchemaValidationError(f"{path} does not match const")
    if "enum" in schema and value not in schema["enum"]:
        raise SchemaValidationError(f"{path} is outside enum")

    if isinstance(value, str):
        if len(value) < schema.get("minLength", 0) or len(value) > schema.get(
            "maxLength", len(value)
        ):
            raise SchemaValidationError(f"{path} violates string length")
        if "pattern" in schema and re.search(schema["pattern"], value) is None:
            raise SchemaValidationError(f"{path} violates pattern")

    if isinstance(value, list):
        if len(value) < schema.get("minItems", 0) or len(value) > schema.get(
            "maxItems", len(value)
        ):
            raise SchemaValidationError(f"{path} violates array length")
        if schema.get("uniqueItems") and len(
            {json.dumps(item, sort_keys=True) for item in value}
        ) != len(value):
            raise SchemaValidationError(f"{path} contains duplicate items")
        for index, item_schema in enumerate(schema.get("prefixItems", [])):
            if index < len(value):
                validate_schema(value[index], item_schema, document, f"{path}[{index}]")
        if "items" in schema:
            for index, item in enumerate(value[len(schema.get("prefixItems", [])) :]):
                validate_schema(item, schema["items"], document, f"{path}[{index}]")

    for item_schema in schema.get("allOf", []):
        evaluated |= validate_schema(value, item_schema, document, path)
    if "oneOf" in schema:
        matches: list[set[str]] = []
        for item_schema in schema["oneOf"]:
            try:
                matches.append(validate_schema(value, item_schema, document, path))
            except SchemaValidationError:
                pass
        if len(matches) != 1:
            raise SchemaValidationError(f"{path} must satisfy exactly one oneOf branch")
        evaluated |= matches[0]

    if isinstance(value, dict):
        required = set(schema.get("required", []))
        missing = required - set(value)
        if missing:
            raise SchemaValidationError(f"{path} omits required fields: {sorted(missing)}")
        properties = schema.get("properties", {})
        for name, property_schema in properties.items():
            if name in value:
                validate_schema(value[name], property_schema, document, f"{path}.{name}")
                evaluated.add(name)
        if "additionalProperties" in schema:
            additional = set(value) - set(properties)
            additional_schema = schema["additionalProperties"]
            if additional_schema is False and additional:
                raise SchemaValidationError(
                    f"{path} contains additional fields: {sorted(additional)}"
                )
            if additional_schema is not False:
                for name in additional:
                    validate_schema(value[name], additional_schema, document, f"{path}.{name}")
                evaluated |= additional
        if "unevaluatedProperties" in schema:
            unevaluated = set(value) - evaluated
            unevaluated_schema = schema["unevaluatedProperties"]
            if unevaluated_schema is False and unevaluated:
                raise SchemaValidationError(
                    f"{path} contains unevaluated fields: {sorted(unevaluated)}"
                )
            if unevaluated_schema is not False:
                for name in unevaluated:
                    validate_schema(value[name], unevaluated_schema, document, f"{path}.{name}")
                evaluated |= unevaluated
    return evaluated


def exact_time(seconds: str) -> dict:
    return {"seconds": seconds, "nanos": 0, "rfc3339": "2023-11-14T22:13:20Z"}


def manifest_projection() -> dict:
    return {
        "manifest_storage_sha256": "ab" * 32,
        "declared_content_hash": "cd" * 32,
        "integrity_verified": False,
        "signature_present": False,
        "embodiment_family": "mobile-manipulator",
        "issued_at": exact_time("1700000000"),
        "sensors": [
            {
                "capability_id": "front-camera",
                "modality": "rgb",
                "coordinate_frames": ["base"],
                "status": "AVAILABLE",
                "maximum_privacy_class": "SITE_INTERNAL",
            }
        ],
        "effectors": [
            {
                "capability_id": "arm",
                "effector_type": "manipulator",
                "coordinate_frames": ["base"],
                "protected_effect_classes": ["contact"],
                "status": "AVAILABLE",
            }
        ],
        "skills": [
            {
                "skill_name": "pick",
                "versions": ["1"],
                "adapter_id": "pick-adapter",
                "certificate_present": False,
                "status": "AVAILABLE",
            }
        ],
        "frames": [
            {
                "frame_id": "base",
                "parent_frame_id": None,
                "transform_present": False,
                "transform_evidence_present": False,
            }
        ],
        "privacy_classes": ["SITE_INTERNAL"],
        "local_model_capabilities": ["object-detection"],
        "network": {
            "public_cloud_available": False,
            "site_network_available": True,
            "estimated_upstream_bytes_per_second": UINT64_MAX,
            "estimated_downstream_bytes_per_second": "2000",
            "supported_transports": ["grpc"],
        },
        "offline_capabilities_defined": False,
        "safety_profile": {
            "profile_id": "site-safe",
            "version": "1",
            "protected_effect_classes": ["contact"],
            "hard_stop_conditions": ["estop"],
            "declared_content_hash": "ef" * 32,
        },
    }


def representative_robot_responses() -> tuple[dict, dict]:
    robot_id = "01989abc-0000-7000-8000-000000000005"
    active = {
        "robot_id": robot_id,
        "active_manifest_version": "2",
        "activation_generation": UINT64_MAX,
        "registered_at": exact_time("1700000001"),
        **manifest_projection(),
    }
    index = {
        "contract_version": "engram.inspector-robot-index/draft-v1",
        "authority_evaluated": False,
        "runtime_capability_evaluated": False,
        "connectivity_status_available": False,
        "access_profile": "engram.local-memory-inspector-capability/v1",
        "declaration_profile": "RETAINED_MANIFEST_DECLARATIONS",
        "projection_profile": "BOUNDED_SAFE_MANIFEST_PROJECTION",
        "projection_omissions": PROJECTION_OMISSIONS,
        "integrity_profile": "UNVERIFIED_DRAFT",
        "robots": [active],
    }
    first = {
        "manifest_version": "1",
        "activation_generation": "1",
        "active_at_read": False,
        "registered_at": exact_time("1700000001"),
        "activated_at": exact_time("1700000001"),
        "change_from_previous_activation": None,
        **manifest_projection(),
    }
    second = {
        "manifest_version": "2",
        "activation_generation": "2",
        "active_at_read": True,
        "registered_at": exact_time("1700000002"),
        "activated_at": exact_time("1700000002"),
        "change_from_previous_activation": {
            "previous_manifest_version": "1",
            "compatibility_kind": "ADDITIVE",
            "changed_domains": ["SKILLS"],
            "invalidates_bindings": True,
            "invalidates_compiled_memory": True,
            "requires_immediate_activation": False,
            "may_require_operator_approval": True,
            "classification_only": True,
        },
        **manifest_projection(),
    }
    history = {
        "contract_version": "engram.inspector-robot-manifest-history/draft-v1",
        "authority_evaluated": False,
        "activation_approval_evaluated": False,
        "runtime_capability_evaluated": False,
        "connectivity_status_available": False,
        "access_profile": "engram.local-memory-inspector-capability/v1",
        "declaration_profile": "RETAINED_MANIFEST_DECLARATIONS",
        "projection_profile": "BOUNDED_SAFE_MANIFEST_PROJECTION",
        "projection_omissions": PROJECTION_OMISSIONS,
        "integrity_profile": "UNVERIFIED_DRAFT",
        "scope_interpretation": "ABSENCE_MEANS_NOT_VISIBLE_IN_CURRENT_SCOPE",
        "diff_basis": "RECOMPUTED_WITH_CURRENT_DRAFT_CLASSIFIER",
        "diff_recorded_at_activation": False,
        "robot_id": robot_id,
        "active_manifest_version_at_read": "2",
        "active_activation_generation_at_read": "2",
        "versions": [first, second],
    }
    return index, history


def expect_schema_rejection(value: object, schema: dict, document: dict, label: str) -> None:
    try:
        validate_schema(value, schema, document)
    except SchemaValidationError:
        return
    raise SystemExit(f"OpenAPI schema accepted {label}")


def main() -> None:
    migration = MIGRATION.read_text(encoding="utf-8")
    digest = hashlib.sha256(MIGRATION.read_bytes()).hexdigest()
    require(
        MANIFEST.read_text(encoding="utf-8"),
        f"{digest}  0020_robot_manifests.sql",
        "migration digest",
    )
    for fragment, label in (
        ("CREATE TABLE engram.robot_manifest_versions", "immutable version relation"),
        ("CREATE TABLE engram.robot_manifest_active", "single active relation"),
        ("CREATE TABLE engram.robot_manifest_activations", "append-only activation history"),
        ("PRIMARY KEY (tenant_id, site_id, robot_id, manifest_version)", "version identity"),
        ("manifest_storage_sha256 bytea NOT NULL", "local idempotency digest"),
        ("integrity_verified boolean NOT NULL DEFAULT false", "unverified integrity boundary"),
        ("activation_generation numeric(20, 0) NOT NULL", "cache generation"),
        ("guard_robot_manifest_activation", "monotonic activation trigger"),
        ("BEFORE INSERT OR UPDATE", "atomic server-owned activation trigger"),
        ("historical robot manifest versions cannot be reactivated", "reactivation rejection"),
        ("NEW.activated_by_actor_id := context_actor_id", "server-owned actor provenance"),
        ("NEW.activated_at := clock_timestamp()", "server-owned time provenance"),
        ("reject_robot_manifest_version_mutation", "immutable version trigger"),
        ("reject_robot_manifest_activation_mutation", "immutable activation history trigger"),
        ("ENABLE ROW LEVEL SECURITY", "RLS enablement"),
        ("FORCE ROW LEVEL SECURITY", "forced RLS"),
        ("AS RESTRICTIVE FOR ALL TO engram_app, engram_readonly", "restrictive context policy"),
        (
            "GRANT SELECT, INSERT ON engram.robot_manifest_versions TO engram_app",
            "bounded version ACL",
        ),
    ):
        require(migration, fragment, label)

    core = (ROOT / "crates/engram-core/src/robot_manifest.rs").read_text(encoding="utf-8")
    for fragment in (
        "pub struct ValidatedRobotManifest",
        "pub struct CompatibilityDiff",
        "pub const fn invalidates_bindings",
        "pub const fn invalidates_compiled_memory",
        "pub fn decode_exact",
    ):
        require(core, fragment, "Core manifest seam")

    registry = (ROOT / "services/hub/src/robots/mod.rs").read_text(encoding="utf-8")
    for fragment in (
        "pub async fn register_manifest",
        "pub struct ActiveManifestToken",
        "MAX_ACTIVE_MANIFEST_BYTES",
        "sum(octet_length(version.manifest_wire))",
        "FOR UPDATE OF active",
        "pub async fn list_manifest_history_in_scoped_transaction",
        "MAX_MANIFEST_HISTORY_VERSIONS",
        "MAX_MANIFEST_HISTORY_BYTES",
        "compatibility_from_previous",
    ):
        require(registry, fragment, "Hub registry seam")

    inspector = (ROOT / "services/inspector-api/src/inspector.rs").read_text(encoding="utf-8")
    require(inspector, '.route("/v1/robots", get(list_robots))', "Inspector route")
    require(
        inspector,
        '"/v1/robots/{robot_id}/manifest-history"',
        "Inspector history route",
    )
    require(inspector, 'integrity_profile: "UNVERIFIED_DRAFT"', "Inspector integrity label")
    require(
        inspector,
        'scope_interpretation: "ABSENCE_MEANS_NOT_VISIBLE_IN_CURRENT_SCOPE"',
        "Scope-filtered absence label",
    )
    require(
        inspector,
        'diff_basis: "RECOMPUTED_WITH_CURRENT_DRAFT_CLASSIFIER"',
        "current Draft recomputation label",
    )
    require(
        inspector,
        "diff_recorded_at_activation: false",
        "historical diff nonclaim",
    )
    require(inspector, "activation_generation.to_string()", "exact generation JSON")
    require(
        inspector,
        "postgres_registered_robot_is_visible_through_route",
        "database-to-route acceptance case",
    )

    robot_page = (ROOT / "ui/inspector/app/robots/index.html").read_text(encoding="utf-8")
    require(robot_page, "robot-registry-form", "robot registry form")
    require(robot_page, "Memory capability", "in-memory capability control")
    robot_app = (ROOT / "ui/inspector/app/robots/app.js").read_text(encoding="utf-8")
    require(robot_app, "LOOPBACK_HOSTNAMES", "loopback-only capability transport")
    require(robot_app, "loadLatestRobotRegistry", "latest-request gate")
    require(robot_app, "loadLatestRobotManifestHistory", "history latest-request gate")
    require(robot_app, "renderRobotManifestHistory", "history renderer")

    main = (ROOT / "services/inspector-api/src/main.rs").read_text(encoding="utf-8")
    require(main, '"/v1/robots/"', "nested robot private-cache classification")
    openapi = OPENAPI.read_text(encoding="utf-8")
    require(openapi, "/v1/robots:", "robot index OpenAPI route")
    require(
        openapi,
        "/v1/robots/{robot_id}/manifest-history:",
        "manifest history OpenAPI route",
    )
    require(
        openapi,
        "RobotManifestHistoryEnvelope:",
        "manifest history OpenAPI schema",
    )
    for omission in PROJECTION_OMISSIONS:
        require(openapi, omission, "manifest projection omission")

    document = parse_openapi(openapi)
    schemas = document["components"]["schemas"]
    index, history = representative_robot_responses()
    validate_schema(index, schemas["RobotIndexEnvelope"], document)
    validate_schema(history, schemas["RobotManifestHistoryEnvelope"], document)

    uint64_pattern = schemas["UInt64Decimal"]["pattern"]
    for accepted in ("0", "1", UINT64_MAX):
        if re.fullmatch(uint64_pattern, accepted) is None:
            raise SystemExit(f"UInt64Decimal rejected {accepted}")
    for rejected in ("00", "-1", UINT64_OVERFLOW):
        if re.fullmatch(uint64_pattern, rejected) is not None:
            raise SystemExit(f"UInt64Decimal accepted {rejected}")

    overflow = copy.deepcopy(index)
    overflow["robots"][0]["activation_generation"] = UINT64_OVERFLOW
    expect_schema_rejection(overflow, schemas["RobotIndexEnvelope"], document, "uint64 overflow")
    undocumented = copy.deepcopy(history)
    undocumented["versions"][0]["undocumented"] = True
    expect_schema_rejection(
        undocumented,
        schemas["RobotManifestHistoryEnvelope"],
        document,
        "an undocumented flattened history field",
    )
    print("RobotManifest static contract checks passed.")


if __name__ == "__main__":
    main()
