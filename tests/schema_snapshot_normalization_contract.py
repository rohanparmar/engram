#!/usr/bin/env python3
"""Pin the additive, semantics-preserving schema snapshot normalization."""

from __future__ import annotations

import hashlib
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1]
MIGRATION = ROOT / "db/migrations/0018_schema_snapshot_normalization.sql"
ROBOT_MANIFEST_MIGRATION = (
    ROOT / "db/migrations/0021_robot_manifest_snapshot_normalization.sql"
)
MANIFEST = ROOT / "db/migrations/manifest.sha256"


class SchemaSnapshotNormalizationContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.sql = MIGRATION.read_text(encoding="utf-8")

    def test_only_the_three_unstable_checks_are_redeclared(self) -> None:
        expected = {
            "claim_edges_v1_canonical_bytes_check",
            "claim_edges_v1_record_time_check",
            "identity_resolution_outcomes_reason_check",
        }
        for name in expected:
            self.assertEqual(self.sql.count(f"DROP CONSTRAINT {name}"), 1)
            self.assertEqual(self.sql.count(f"ADD CONSTRAINT {name} CHECK"), 1)
        self.assertEqual(self.sql.count("DROP CONSTRAINT"), len(expected))
        self.assertEqual(self.sql.count("ADD CONSTRAINT"), len(expected))

    def test_between_is_expanded_without_weakening_bounds(self) -> None:
        executable_sql = "\n".join(
            line for line in self.sql.splitlines() if not line.lstrip().startswith("--")
        )
        self.assertNotIn(" BETWEEN ", executable_sql)
        for predicate in (
            "octet_length(canonical_v1_bytes) >= 1",
            "octet_length(canonical_v1_bytes) <= 270336",
            "recorded_at_seconds >= -62135596800",
            "recorded_at_seconds <= 253402300799",
            "recorded_at_nanos >= 0",
            "recorded_at_nanos <= 999999999",
            "octet_length(reason) >= 1",
            "octet_length(reason) <= 256",
            "reason = btrim(reason)",
        ):
            self.assertIn(predicate, self.sql)

    def test_manifest_pins_exact_migration_bytes(self) -> None:
        digest = hashlib.sha256(MIGRATION.read_bytes()).hexdigest()
        entries = MANIFEST.read_text(encoding="utf-8").splitlines()
        expected = f"{digest}  0018_schema_snapshot_normalization.sql"
        self.assertEqual(entries.count(expected), 1)
        migration_names = [entry.split("  ", maxsplit=1)[1] for entry in entries]
        self.assertEqual(migration_names, sorted(migration_names))


class RobotManifestSnapshotNormalizationContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.sql = ROBOT_MANIFEST_MIGRATION.read_text(encoding="utf-8")

    def test_only_the_unstable_robot_manifest_check_is_redeclared(self) -> None:
        name = "robot_manifest_versions_manifest_version_check"
        self.assertEqual(self.sql.count(f"DROP CONSTRAINT {name}"), 1)
        self.assertEqual(self.sql.count(f"ADD CONSTRAINT {name} CHECK"), 1)
        self.assertEqual(self.sql.count("DROP CONSTRAINT"), 1)
        self.assertEqual(self.sql.count("ADD CONSTRAINT"), 1)

    def test_between_is_expanded_without_weakening_manifest_version_bounds(self) -> None:
        executable_sql = "\n".join(
            line for line in self.sql.splitlines() if not line.lstrip().startswith("--")
        )
        self.assertNotIn(" BETWEEN ", executable_sql)
        for predicate in (
            "octet_length(manifest_version) >= 1",
            "octet_length(manifest_version) <= 256",
            "manifest_version = btrim(manifest_version)",
            "manifest_version !~ '[^\\x20-\\x7e]'",
        ):
            self.assertIn(predicate, self.sql)

    def test_manifest_pins_exact_robot_manifest_normalization_bytes(self) -> None:
        digest = hashlib.sha256(ROBOT_MANIFEST_MIGRATION.read_bytes()).hexdigest()
        entries = MANIFEST.read_text(encoding="utf-8").splitlines()
        expected = f"{digest}  0021_robot_manifest_snapshot_normalization.sql"
        self.assertEqual(entries.count(expected), 1)


if __name__ == "__main__":
    unittest.main()
