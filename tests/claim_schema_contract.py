#!/usr/bin/env python3
"""Connection-free contract checks for the M2-002 Claim migration."""

from __future__ import annotations

from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[1]
MIGRATION = ROOT / "db" / "migrations" / "0011_append_only_claims.sql"
ENTITY_MIGRATION = ROOT / "db" / "migrations" / "0010_entity_registry.sql"


class ClaimSchemaContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.source = MIGRATION.read_text(encoding="utf-8")
        cls.normalized_source = " ".join(cls.source.split())
        cls.entity_source = ENTITY_MIGRATION.read_text(encoding="utf-8")

    def test_versioned_scalar_value_contract_is_lossless_for_new_claims(self) -> None:
        self.assertIn("CREATE TYPE engram.claim_value_kind AS ENUM", self.source)
        for kind in (
            "ENTITY",
            "STRING",
            "INTEGER",
            "FLOAT",
            "BOOLEAN",
            "TIMESTAMP",
            "DURATION",
            "SPATIAL_POSE",
            "JSON",
            "BYTES",
            "GEOMETRY",
        ):
            self.assertRegex(self.source, rf"'{kind}'")
        for column in (
            "claim_contract_version smallint NOT NULL DEFAULT 0",
            "value_kind engram.claim_value_kind",
            "value_protobuf bytea",
            "value_sha256 bytea",
            "scalar_bytes bytea",
        ):
            self.assertIn(column, self.source)
        self.assertIn("claims_v1_value_contract_check", self.source)
        self.assertIn("claim_contract_version = 0", self.source)
        self.assertIn("claim_contract_version = 1", self.source)
        self.assertIn("public.digest(value_protobuf, 'sha256')", self.source)

    def test_canonical_bitemporal_sidecars_have_protobuf_bounds(self) -> None:
        for column in (
            "valid_from_seconds bigint",
            "valid_from_nanos integer",
            "valid_until_seconds bigint",
            "valid_until_nanos integer",
            "scope_valid_from_seconds bigint",
            "scope_valid_from_nanos integer",
            "scope_valid_until_seconds bigint",
            "scope_valid_until_nanos integer",
            "recorded_at_seconds bigint",
            "recorded_at_nanos integer",
        ):
            self.assertIn(column, self.source)
        self.assertIn("claims_v1_valid_time_check", self.source)
        self.assertIn("claims_v1_scope_time_check", self.source)
        self.assertIn("claims_v1_recorded_time_check", self.source)
        self.assertIn("BETWEEN -62135596800 AND 253402300799", self.source)
        self.assertIn("BETWEEN 0 AND 999999999", self.source)
        self.assertIn("valid_until_seconds IS NULL", self.source)
        self.assertIn("upper(valid_time) IS NULL", self.source)
        self.assertIn("protobuf_timestamp_upper_projection", self.source)
        self.assertIn("WHEN nanos % 1000 = 0", self.source)

    def test_record_time_is_overwritten_from_one_database_clock_sample(self) -> None:
        function = self.source.split(
            "CREATE FUNCTION engram.prepare_claim_record_time()", 1
        )[1].split("CREATE TRIGGER prepare_claim_record_time", 1)[0]
        self.assertEqual(function.count("clock_timestamp()"), 1)
        self.assertIn("NEW.recorded_at := recorded_clock", function)
        self.assertIn("NEW.recorded_at_seconds", function)
        self.assertIn("NEW.recorded_at_nanos", function)
        self.assertIn("BEFORE INSERT ON engram.claims", self.source)

    def test_scope_authority_embodiment_and_retry_receipt_are_bounded(self) -> None:
        for column in (
            "visibility_groups text[] NOT NULL DEFAULT ARRAY[]::text[]",
            "authority_id uuid",
            "authority_epoch numeric(20, 0)",
            "embodiment_requirement_protobufs bytea[] NOT NULL DEFAULT ARRAY[]::bytea[]",
            "embodiment_requirement_sha256s bytea[] NOT NULL DEFAULT ARRAY[]::bytea[]",
            "append_request_sha256 bytea",
        ):
            self.assertIn(column, self.source)
        self.assertIn("claims_v1_scope_receipt_check", self.source)
        self.assertIn("18446744073709551615", self.source)
        self.assertIn("engram.bounded_unique_ascii_tokens", self.source)
        self.assertIn("engram.bounded_canonical_byte_values", self.source)
        self.assertIn("cardinality(embodiment_requirement_protobufs) = 0", self.source)
        self.assertIn("uuid_extract_version(authority_id) IS NOT DISTINCT FROM 7", self.source)
        self.assertIn("authority_id IS NULL AND authority_epoch IS NULL", self.source)
        self.assertIn("authority_id IS NOT NULL AND authority_epoch IS NOT NULL", self.source)

    def test_v1_model_provenance_is_typed_and_complete(self) -> None:
        self.assertIn("claims_v1_finite_confidence_check", self.source)
        self.assertIn("claims_v1_model_provenance_check", self.source)
        for proposer in ("HUMAN", "ROBOT", "MODEL", "SERVICE", "EXTERNAL_SYSTEM"):
            self.assertRegex(self.source, rf"'{proposer}'")
        self.assertIn("model_id", self.source)
        self.assertIn("model_content_hash bytea", self.source)
        self.assertIn("input_hash", self.source)
        self.assertIn("prompt_hash", self.source)
        self.assertIn("octet_length(model_content_hash) = 32", self.source)
        self.assertIn(
            "claim_contract_version = 0\n            AND model_content_hash IS NULL",
            self.source,
        )
        self.assertIn(
            "proposer_type = 'MODEL'\n                    AND status = 'PROPOSED'",
            self.source,
        )
        self.assertIn(
            "proposer_type <> 'MODEL'\n                    AND model_id IS NULL\n                    AND model_content_hash IS NULL\n                    AND input_hash IS NULL\n                    AND prompt_hash IS NULL",
            self.source,
        )

    def test_future_raw_inserts_cannot_select_the_legacy_contract(self) -> None:
        self.assertIn(
            "ALTER COLUMN claim_contract_version SET DEFAULT 1",
            self.source,
        )
        guard = self.source.split(
            "CREATE FUNCTION engram.guard_claim_parent_references()", 1
        )[1].split("CREATE TRIGGER guard_claim_parent_references", 1)[0]
        self.assertIn("NEW.claim_contract_version <> 1", guard)
        self.assertNotIn("IF NEW.claim_contract_version = 0 THEN\n        RETURN NEW", guard)

    def test_parent_guard_uses_current_scope_and_visible_parents(self) -> None:
        guard = self.source.split(
            "CREATE FUNCTION engram.guard_claim_parent_references()", 1
        )[1].split("CREATE TRIGGER guard_claim_parent_references", 1)[0]
        for context_function in (
            "engram.current_tenant_id()",
            "engram.current_site_id()",
            "engram.current_actor_id()",
            "engram.current_purpose()",
        ):
            self.assertIn(context_function, guard)
        for table in (
            "engram.sites",
            "engram.events",
            "engram.event_admission_records",
            "engram.actors",
        ):
            self.assertIn(table, guard)
        self.assertIn("NEW.claim_contract_version <> 1", guard)
        self.assertIn("NEW.purpose_scope IS DISTINCT FROM", guard)
        self.assertIn("claim parent invariant violation", guard)
        self.assertIn("USING ERRCODE = '23514'", guard)
        self.assertIn("SET search_path = pg_catalog", guard)

    def test_new_functions_are_invokers_and_not_directly_executable(self) -> None:
        self.assertNotIn("SECURITY DEFINER", self.source)
        for function in (
            "bounded_unique_ascii_tokens(text[], integer, integer)",
            "bounded_canonical_byte_values(bytea[], bytea[], integer, integer, integer)",
            "protobuf_timestamp_projection(bigint, integer)",
            "protobuf_timestamp_upper_projection(bigint, integer)",
        ):
            self.assertIn(
                f"REVOKE ALL ON FUNCTION engram.{function} FROM PUBLIC",
                self.normalized_source,
            )
            self.assertIn(
                f"GRANT EXECUTE ON FUNCTION engram.{function} TO engram_app",
                self.normalized_source,
            )
        for function in (
            "prepare_claim_record_time()",
            "guard_claim_parent_references()",
        ):
            self.assertIn(f"REVOKE ALL ON FUNCTION engram.{function} FROM PUBLIC", self.source)
            self.assertIn(
                f"REVOKE ALL ON FUNCTION engram.{function}\n    FROM engram_app, engram_readonly",
                self.source,
            )

    def test_existing_entity_lock_and_claim_immutability_are_not_weakened(self) -> None:
        claim_guard = self.entity_source.split(
            "CREATE FUNCTION engram.guard_claim_entity_references()", 1
        )[1].split("CREATE TRIGGER guard_entity_insert", 1)[0]
        self.assertIn("ORDER BY endpoint.entity_id", claim_guard)
        self.assertIn("FOR SHARE", claim_guard)
        self.assertNotRegex(
            self.source,
            re.compile(
                r"DROP\s+TRIGGER\s+guard_claim_entity_references|"
                r"DISABLE\s+TRIGGER\s+guard_claim_entity_references|"
                r"DROP\s+POLICY\s+engram_context_guard|"
                r"DISABLE\s+ROW\s+LEVEL\s+SECURITY|"
                r"DROP\s+TRIGGER\s+reject_immutable_mutation",
                re.IGNORECASE,
            ),
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
