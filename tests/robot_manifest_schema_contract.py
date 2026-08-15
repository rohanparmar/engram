#!/usr/bin/env python3
"""Static M3-007A registry, invalidation, and Inspector contract checks."""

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
        ("PRIMARY KEY (tenant_id, site_id, robot_id, manifest_version)", "version identity"),
        ("manifest_storage_sha256 bytea NOT NULL", "local idempotency digest"),
        ("integrity_verified boolean NOT NULL DEFAULT false", "unverified integrity boundary"),
        ("activation_generation numeric(20, 0) NOT NULL", "cache generation"),
        ("guard_robot_manifest_activation", "monotonic activation trigger"),
        ("reject_robot_manifest_version_mutation", "immutable version trigger"),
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
        "pub async fn require_current",
        "RobotRegistryError::StaleToken",
        "FOR UPDATE OF active",
    ):
        require(registry, fragment, "Hub registry seam")

    inspector = (ROOT / "services/inspector-api/src/inspector.rs").read_text(encoding="utf-8")
    require(inspector, '.route("/v1/robots", get(list_robots))', "Inspector route")
    require(inspector, 'integrity_profile: "UNVERIFIED_DRAFT"', "Inspector integrity label")

    robot_page = (ROOT / "ui/inspector/app/robots/index.html").read_text(encoding="utf-8")
    require(robot_page, "robot-registry-form", "robot registry form")
    require(robot_page, "Memory capability", "in-memory capability control")
    print("RobotManifest static contract checks passed.")


if __name__ == "__main__":
    main()
