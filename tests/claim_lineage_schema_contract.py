#!/usr/bin/env python3
"""Connection-free contract checks for the M2-003 Claim-lineage migrations."""

from __future__ import annotations

from hashlib import sha256
from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[1]
ENUM_MIGRATION = ROOT / "db" / "migrations" / "0012_claim_edge_corrects_enum.sql"
LINEAGE_MIGRATION = ROOT / "db" / "migrations" / "0013_claim_lineage_edges.sql"
CORRECTION_AUDIT_MIGRATION = (
    ROOT / "db" / "migrations" / "0016_memory_correction_audit.sql"
)
MIGRATION_MANIFEST = ROOT / "db" / "migrations" / "manifest.sha256"
BASE_SCHEMA = ROOT / "db" / "migrations" / "0002_core_schema.sql"
SECURITY_MIGRATION = (
    ROOT / "db" / "migrations" / "0003_rls_privileges_and_immutability.sql"
)
LINT_SCRIPT = ROOT / "scripts" / "lint.sh"
TEST_SCRIPT = ROOT / "scripts" / "test.sh"


class ClaimLineageSchemaContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.enum_source = ENUM_MIGRATION.read_text(encoding="utf-8")
        cls.source = LINEAGE_MIGRATION.read_text(encoding="utf-8")
        cls.normalized_source = " ".join(cls.source.split())
        cls.correction_audit_source = CORRECTION_AUDIT_MIGRATION.read_text(
            encoding="utf-8"
        )
        cls.base_source = BASE_SCHEMA.read_text(encoding="utf-8")
        cls.security_source = SECURITY_MIGRATION.read_text(encoding="utf-8")
        cls.lint_source = LINT_SCRIPT.read_text(encoding="utf-8")
        cls.test_source = TEST_SCRIPT.read_text(encoding="utf-8")

    def test_corrects_is_committed_in_its_own_migration(self) -> None:
        self.assertIn(
            "ALTER TYPE engram.claim_edge_kind ADD VALUE 'CORRECTS'",
            self.enum_source,
        )
        self.assertNotIn("CREATE TABLE", self.enum_source)
        self.assertNotIn("ALTER TABLE engram.claim_edges", self.enum_source)

    def test_existing_table_is_versioned_without_inventing_legacy_identity(self) -> None:
        self.assertIn("CREATE TABLE engram.claim_edges", self.base_source)
        self.assertIn("ALTER TABLE engram.claim_edges", self.source)
        self.assertNotIn("CREATE TABLE engram.claim_lineage_edges", self.source)
        self.assertIn(
            "ADD COLUMN claim_edge_contract_version smallint NOT NULL DEFAULT 0",
            self.source,
        )
        self.assertIn(
            "ALTER COLUMN claim_edge_contract_version SET DEFAULT 1", self.source
        )
        self.assertIn("DROP CONSTRAINT claim_edges_pkey", self.source)
        self.assertIn("ALTER COLUMN to_claim_id DROP NOT NULL", self.source)
        self.assertIn("claim_edges_v0_tuple_unique", self.source)
        self.assertIn("WHERE claim_edge_contract_version = 0", self.source)
        self.assertIn("claim_edges_v1_scope_edge_id_unique", self.source)
        self.assertIn("WHERE claim_edge_contract_version = 1", self.source)
        self.assertIn("claim_edges_versioned_contract_check", self.source)
        self.assertIn("claim_edge_contract_version = 0", self.source)
        self.assertIn("claim_edge_contract_version = 1", self.source)

    def test_v1_has_uuid_identity_and_exactly_one_target_shape(self) -> None:
        for column in (
            "ADD COLUMN edge_id uuid",
            "ADD COLUMN target_event_id uuid",
            "ADD COLUMN target_evidence_reference_ordinal integer",
        ):
            self.assertIn(column, self.source)
        self.assertIn("uuid_extract_version(edge_id) IS NOT DISTINCT FROM 7", self.source)
        self.assertIn("claim_edges_v1_one_target_check", self.source)
        self.assertIn("to_claim_id IS NOT NULL", self.source)
        self.assertIn("target_event_id IS NOT NULL", self.source)
        self.assertIn("target_evidence_reference_ordinal IS NOT NULL", self.source)
        self.assertIn("REFERENCES engram.event_mcap_evidence_references", self.source)
        # Tenant and Site are always present. MATCH FULL would therefore reject
        # the NULL evidence pair used by Claim-to-Claim edges. The separate
        # one-target constraint makes Event ID and ordinal move together.
        self.assertIn("MATCH SIMPLE", self.source)
        self.assertNotIn("MATCH FULL", self.source)
        self.assertIn("target_evidence_reference_ordinal BETWEEN 0 AND 255", self.source)
        for evidence_kind in ("SUPPORTS", "CONTRADICTS", "DERIVED_FROM", "DEPENDS_ON"):
            self.assertRegex(self.source, rf"'{evidence_kind}'")

    def test_provenance_canonical_bytes_and_record_time_are_complete(self) -> None:
        for column in (
            "ADD COLUMN proposed_by_actor_id uuid",
            "ADD COLUMN proposer_type text",
            "ADD COLUMN proposer_version text",
            "ADD COLUMN model_id uuid",
            "ADD COLUMN model_content_hash bytea",
            "ADD COLUMN input_hash bytea",
            "ADD COLUMN prompt_hash bytea",
            "ADD COLUMN authority_id uuid",
            "ADD COLUMN authority_epoch numeric(20, 0)",
            "ADD COLUMN metadata jsonb",
            "ADD COLUMN metadata_protobuf bytea",
            "ADD COLUMN metadata_sha256 bytea",
            "ADD COLUMN canonical_v1_bytes bytea",
            "ADD COLUMN canonical_v1_sha256 bytea",
            "ADD COLUMN append_request_sha256 bytea",
            "ADD COLUMN recorded_at timestamptz",
            "ADD COLUMN recorded_at_seconds bigint",
            "ADD COLUMN recorded_at_nanos integer",
        ):
            self.assertIn(column, self.source)
        self.assertIn("claim_edges_v1_model_provenance_check", self.source)
        self.assertIn("proposer_type = 'MODEL'", self.source)
        self.assertIn("uuid_extract_version(model_id) IS NOT DISTINCT FROM 7", self.source)
        self.assertIn("octet_length(model_content_hash) = 32", self.source)
        self.assertIn("proposer_type <> 'MODEL'", self.source)
        self.assertIn("model_id IS NULL", self.source)
        self.assertIn("octet_length(metadata_protobuf) BETWEEN 0 AND 262144", self.source)
        self.assertIn("pg_column_size(metadata) <= 2097152", self.source)
        self.assertIn("octet_length(canonical_v1_bytes) BETWEEN 1 AND 270336", self.source)
        self.assertIn("metadata_sha256 = public.digest(metadata_protobuf, 'sha256')", self.source)
        self.assertIn(
            "canonical_v1_sha256 = public.digest(canonical_v1_bytes, 'sha256')",
            self.normalized_source,
        )
        self.assertIn("append_request_sha256 = canonical_v1_sha256", self.source)

        function = self.source.split(
            "CREATE FUNCTION engram.prepare_claim_edge_record_time()", 1
        )[1].split("CREATE TRIGGER prepare_claim_edge_record_time", 1)[0]
        self.assertEqual(function.count("clock_timestamp()"), 1)
        self.assertIn("NEW.recorded_at := recorded_clock", function)
        self.assertIn("NEW.recorded_at_seconds", function)
        self.assertIn("NEW.recorded_at_nanos", function)

    def test_invoker_guard_requires_exact_scope_and_visible_canonical_parents(self) -> None:
        guard = self.source.split(
            "CREATE FUNCTION engram.guard_claim_edge_v1_parents()", 1
        )[1].split("CREATE TRIGGER guard_claim_edge_v1_parents", 1)[0]
        self.assertNotIn("SECURITY DEFINER", self.source)
        self.assertIn("SET search_path = pg_catalog", guard)
        for context_function in (
            "engram.current_tenant_id()",
            "engram.current_site_id()",
            "engram.current_actor_id()",
            "engram.current_purpose()",
        ):
            self.assertIn(context_function, guard)
        self.assertIn("NEW.claim_edge_contract_version <> 1", guard)
        self.assertIn("NEW.proposed_by_actor_id IS DISTINCT FROM", guard)
        self.assertIn(
            "NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]::text[]",
            guard,
        )
        for parent in (
            "engram.sites",
            "engram.claims AS source_claim",
            "engram.claims AS target_claim",
            "engram.events AS source_event",
            "engram.event_admission_records AS source_admission",
            "engram.actors AS proposer",
            "engram.event_mcap_evidence_references AS evidence_reference",
            "engram.event_admission_records AS evidence_admission",
        ):
            self.assertIn(parent, guard)
        self.assertGreaterEqual(guard.count("claim_contract_version = 1"), 2)
        self.assertIn("claim edge parent invariant violation", guard)
        self.assertIn("USING ERRCODE = '23514'", guard)

        self.assertIn("engram.bounded_unique_ascii_tokens(purpose_scope, 1, 256)", self.source)

    def test_symmetric_order_and_cycle_families_are_enforced(self) -> None:
        self.assertIn("claim_edges_v1_no_self_loop_check", self.source)
        self.assertIn("claim_edges_v1_symmetric_order_check", self.source)
        self.assertIn("from_claim_id < to_claim_id", self.source)
        self.assertIn("'CONTRADICTS', 'SAME_PROPOSITION_AS'", self.source)
        family = self.source.split(
            "CREATE FUNCTION engram.claim_edge_cycle_family(", 1
        )[1].split("CREATE FUNCTION engram.prevent_claim_edge_cycle", 1)[0]
        for kind, expected in (
            ("SUPERSEDES", "REPLACEMENT"),
            ("CORRECTS", "REPLACEMENT"),
            ("DERIVED_FROM", "DEPENDENCY"),
            ("DEPENDS_ON", "DEPENDENCY"),
            ("SUPPORTS", "SUPPORT"),
            ("NARROWS_SCOPE_OF", "SCOPE"),
        ):
            self.assertIn(f"'{kind}'", family)
            self.assertIn(f"'{expected}'", family)
        self.assertIn("ELSE NULL", family)

        guard = self.source.split(
            "CREATE FUNCTION engram.prevent_claim_edge_cycle()", 1
        )[1].split("CREATE TRIGGER lock_and_prevent_claim_edge_cycle", 1)[0]
        self.assertLess(guard.index("pg_advisory_xact_lock"), guard.index("WITH RECURSIVE"))
        self.assertIn("NEW.tenant_id::text", guard)
        self.assertIn("NEW.site_id::text", guard)
        self.assertIn("NEW.purpose_scope[1]", guard)
        self.assertIn("current_setting('transaction_isolation')", guard)
        self.assertIn("<> 'read committed'", guard)
        self.assertIn("USING ERRCODE = '25001'", guard)
        self.assertIn("engram.claim_edges AS existing", guard)
        self.assertIn("existing.to_claim_id", guard)
        self.assertIn("reachable.claim_id = NEW.from_claim_id", guard)
        self.assertIn("claim edge cycle invariant violation", guard)
        self.assertIn("CREATE TRIGGER lock_and_prevent_claim_edge_cycle", self.source)

    def test_adjacency_indexes_and_existing_security_are_preserved(self) -> None:
        for index in (
            "claim_edges_v1_outgoing_idx",
            "claim_edges_v1_incoming_idx",
            "claim_edges_v1_evidence_idx",
            "claim_edges_v1_cycle_idx",
        ):
            self.assertIn(f"CREATE INDEX {index}", self.source)
        self.assertIn("from_claim_id, edge_id", self.normalized_source)
        self.assertIn("to_claim_id, edge_id", self.normalized_source)
        self.assertIn(
            "target_event_id, target_evidence_reference_ordinal, edge_id",
            self.normalized_source,
        )
        self.assertIn(
            "engram.claim_edge_cycle_family(edge_kind), from_claim_id, to_claim_id, edge_id",
            self.normalized_source,
        )

        self.assertIn("'claim_edges'", self.security_source)
        self.assertIn(
            "BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.%1$I", self.security_source
        )
        self.assertNotRegex(
            self.source,
            re.compile(
                r"DROP\s+TRIGGER\s+reject_immutable_mutation|"
                r"DROP\s+POLICY\s+engram_context_guard|"
                r"DISABLE\s+ROW\s+LEVEL\s+SECURITY|"
                r"NO\s+FORCE\s+ROW\s+LEVEL\s+SECURITY",
                re.IGNORECASE,
            ),
        )
        for function in (
            "prepare_claim_edge_record_time()",
            "guard_claim_edge_v1_parents()",
            "prevent_claim_edge_cycle()",
        ):
            self.assertIn(
                f"REVOKE ALL ON FUNCTION engram.{function} FROM PUBLIC",
                self.normalized_source,
            )

    def test_root_lint_and_test_gates_run_the_schema_contract(self) -> None:
        command = "python3 tests/claim_lineage_schema_contract.py"
        self.assertIn(command, self.lint_source)
        self.assertIn(command, self.test_source)

    def test_correction_audit_is_typed_immutable_and_manifest_bound(self) -> None:
        for required in (
            "CREATE TABLE engram.memory_correction_audit",
            "target_claim_id uuid NOT NULL",
            "new_claim_id uuid NOT NULL",
            "actor_id uuid NOT NULL",
            "event_content_sha256 bytea NOT NULL",
            "CREATE FUNCTION engram.append_memory_correction_audit(",
            "SECURITY INVOKER",
            "NEW.accepted_at := clock_timestamp()",
            "JOIN engram.event_admission_records AS correction_admission",
            "correction_edge.edge_kind = 'CORRECTS'",
            "correction_edge.from_claim_id = NEW.new_claim_id",
            "correction_edge.to_claim_id = NEW.target_claim_id",
            "correcting_claim.source_event_id = NEW.correction_event_id",
            "correcting_claim.proposed_by_actor_id = NEW.actor_id",
            "correcting_claim.authority_id = NEW.authority_id",
            "correction_event.content_hash = NEW.event_content_sha256",
            "correction_event.event_type = 'engram.memory.correction.recorded'",
            "correction_event.schema_version = 'draft-0001'",
            "'type.googleapis.com/engram.v1.CorrectMemoryRequest'",
            "substring(correction_admission.schema_receipt FROM 98 FOR 32)",
            "'03f834fee3f4a173207d4691211703efe8f15bffc46ff4aa9096ab9b465aa416'",
            "substring(correction_admission.schema_receipt FROM 130 FOR 32)",
            "'e1abf391a8293add55b94ed3c1f78bd13c1a91b1335bcf25a871180cff4ef7c3'",
            "correction_event.trace_id IS NOT DISTINCT FROM NEW.trace_id",
            "correcting_claim.predicate = target_claim.predicate",
            "correcting_claim.subject_entity_id = target_claim.subject_entity_id",
            "correcting_claim.object_entity_id <> target_claim.object_entity_id",
            "correcting_claim.visibility_groups = target_claim.visibility_groups",
            "correcting_claim.privacy_class = target_claim.privacy_class",
            "engram.context_matches(tenant_id, site_id, purpose_scope)",
            "BEFORE UPDATE OR DELETE OR TRUNCATE ON engram.memory_correction_audit",
            "GRANT EXECUTE ON FUNCTION engram.append_memory_correction_audit(",
        ):
            self.assertIn(required, self.correction_audit_source)
        self.assertNotIn(
            "INSERT INTO engram.audit_events",
            self.correction_audit_source,
        )
        self.assertNotIn(
            "GRANT SELECT, INSERT ON engram.memory_correction_audit",
            self.correction_audit_source,
        )
        self.assertNotIn("rationale_sha256 bytea", self.correction_audit_source)
        self.assertNotIn("operation_sha256 bytea", self.correction_audit_source)
        insert_grant = re.search(
            r"GRANT INSERT \((.*?)\) ON engram\.memory_correction_audit TO engram_app",
            self.correction_audit_source,
            flags=re.DOTALL,
        )
        self.assertIsNotNone(insert_grant)
        granted_columns = insert_grant.group(1)
        self.assertNotIn("accepted_at", granted_columns)
        self.assertNotIn("event_content_sha256", granted_columns)

        entries = {
            name: checksum
            for checksum, name in (
                line.split("  ", 1)
                for line in MIGRATION_MANIFEST.read_text(encoding="utf-8").splitlines()
            )
        }
        self.assertEqual(
            entries.get(CORRECTION_AUDIT_MIGRATION.name),
            sha256(CORRECTION_AUDIT_MIGRATION.read_bytes()).hexdigest(),
        )


if __name__ == "__main__":
    unittest.main(verbosity=2)
