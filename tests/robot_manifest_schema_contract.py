#!/usr/bin/env python3
"""Static M3-007A/B registry, history, invalidation, and Inspector checks."""

from __future__ import annotations

import hashlib
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
MIGRATION = ROOT / "db/migrations/0020_robot_manifests.sql"
MANIFEST = ROOT / "db/migrations/manifest.sha256"


def require(source: str, fragment: str, label: str) -> None:
    if fragment not in source:
        raise SystemExit(f"missing {label}: {fragment}")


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
        ("GRANT SELECT, INSERT ON engram.robot_manifest_versions TO engram_app", "bounded version ACL"),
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
    openapi = (ROOT / "api/openapi.yaml").read_text(encoding="utf-8")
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
    print("RobotManifest static contract checks passed.")


if __name__ == "__main__":
    main()
