#!/usr/bin/env python3
"""Connection-free contract checks for canonical-v1 bitemporal Claim queries."""

from __future__ import annotations

from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[1]
MIGRATION = ROOT / "db" / "migrations" / "0014_bitemporal_claim_query.sql"
HUB_ADAPTER = ROOT / "services" / "hub" / "src" / "query" / "time.rs"
LINT_SCRIPT = ROOT / "scripts" / "lint.sh"
TEST_SCRIPT = ROOT / "scripts" / "test.sh"


class BitemporalClaimQueryContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.migration = MIGRATION.read_text(encoding="utf-8")
        cls.adapter = HUB_ADAPTER.read_text(encoding="utf-8")
        cls.normalized_adapter = " ".join(cls.adapter.split())

    def test_forward_migration_adds_only_canonical_v1_query_indexes(self) -> None:
        self.assertNotIn("ALTER TABLE engram.claims", self.migration)
        self.assertNotIn("claim_contract_version = 0", self.migration)
        self.assertIn("claims_v1_subject_predicate_valid_time_gist_idx", self.migration)
        self.assertRegex(
            self.migration,
            re.compile(
                r"USING\s+gist\s*\(\s*tenant_id,\s*site_id,\s*"
                r"subject_entity_id,\s*predicate,\s*valid_time\s*\)",
                re.IGNORECASE,
            ),
        )
        self.assertIn("claims_v1_subject_predicate_recorded_at_idx", self.migration)
        for column in (
            "tenant_id",
            "site_id",
            "subject_entity_id",
            "predicate",
            "recorded_at",
            "recorded_at_seconds",
            "recorded_at_nanos",
            "claim_id",
        ):
            self.assertIn(column, self.migration)
        self.assertEqual(self.migration.count("WHERE claim_contract_version = 1"), 2)

    def test_world_at_pairs_index_range_with_exact_sidecar_refinement(self) -> None:
        self.assertIn("valid_time @>", self.adapter)
        self.assertIn("(valid_from_seconds, valid_from_nanos) <=", self.normalized_adapter)
        self.assertIn("(valid_until_seconds, valid_until_nanos) >", self.normalized_adapter)

    def test_overlap_pairs_index_range_with_exact_half_open_refinement(self) -> None:
        self.assertIn("valid_time &&", self.adapter)
        self.assertIn("protobuf_timestamp_upper_projection", self.adapter)
        self.assertIn("(valid_from_seconds, valid_from_nanos) <", self.normalized_adapter)
        self.assertIn("(valid_until_seconds, valid_until_nanos) >", self.normalized_adapter)

    def test_record_snapshot_and_diff_pair_index_predicates_with_exact_refinement(self) -> None:
        self.assertIn("recorded_at <=", self.adapter)
        self.assertIn("(recorded_at_seconds, recorded_at_nanos) <=", self.normalized_adapter)
        self.assertIn("recorded_at >", self.adapter)
        self.assertIn("(recorded_at_seconds, recorded_at_nanos) >", self.normalized_adapter)
        self.assertIn("(earlier_record_as_of, later_record_as_of]", self.adapter)

    def test_queries_are_scoped_versioned_parameterized_and_bounded(self) -> None:
        for contract in (
            "tenant_id = engram.current_tenant_id()",
            "site_id = engram.current_site_id()",
            "claim_contract_version = 1",
            "candidate.subject_entity_id = $1",
            "candidate.predicate = $2",
            "FROM engram.entities AS visible_subject",
            "visible_subject.entity_id = candidate.subject_entity_id",
            "candidate.object_entity_id IS NULL",
            "FROM engram.entities AS visible_object",
            "visible_object.entity_id = candidate.object_entity_id",
            "DatabasePreCommitRecorderStamp",
            "ORDER BY claim_id",
            "LIMIT",
        ):
            self.assertIn(contract, self.adapter)
        self.assertNotRegex(self.adapter, re.compile(r"claim_contract_version\s*=\s*0"))

    def test_static_contract_is_wired_into_repository_gates(self) -> None:
        command = "python3 tests/bitemporal_claim_query_contract.py"
        self.assertIn(command, LINT_SCRIPT.read_text(encoding="utf-8"))
        self.assertIn(command, TEST_SCRIPT.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main(verbosity=2)
