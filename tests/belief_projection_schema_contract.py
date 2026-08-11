#!/usr/bin/env python3
"""Connection-free contract checks for M2-006 Belief projection persistence."""

from __future__ import annotations

import hashlib
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1]
MIGRATION = ROOT / "db" / "migrations" / "0015_belief_projection.sql"
MANIFEST = ROOT / "db" / "migrations" / "manifest.sha256"
LEGACY_OWNERSHIP = ROOT / "services" / "inspector-api" / "src" / "ownership.rs"


class BeliefProjectionSchemaContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.source = MIGRATION.read_text(encoding="utf-8")
        cls.legacy_ownership_source = LEGACY_OWNERSHIP.read_text(encoding="utf-8")

    def test_existing_belief_tables_are_versioned_without_relabeling_v0(self) -> None:
        for table in (
            "beliefs_current",
            "belief_history",
            "belief_current_claims",
            "belief_history_claims",
        ):
            self.assertIn(f"ALTER TABLE engram.{table}", self.source)
        self.assertIn(
            "ADD COLUMN belief_contract_version smallint NOT NULL DEFAULT 0",
            self.source,
        )
        self.assertNotIn("ALTER COLUMN belief_contract_version SET DEFAULT 1", self.source)
        self.assertNotIn("UPDATE engram.beliefs_current", self.source)
        self.assertNotIn("UPDATE engram.belief_history", self.source)
        self.assertNotIn("reject_legacy_belief_write", self.source)

    def test_legacy_ownership_writes_remain_on_the_trusted_v0_seam(self) -> None:
        for write in (
            "UPDATE engram.beliefs_current",
            "INSERT INTO engram.beliefs_current",
            "INSERT INTO engram.belief_history",
            '"belief_current_claims"',
            '"belief_history_claims"',
        ):
            self.assertIn(write, self.legacy_ownership_source)
        self.assertNotIn("belief_contract_version", self.legacy_ownership_source)
        self.assertEqual(
            self.source.count(
                "ADD COLUMN belief_contract_version smallint NOT NULL DEFAULT 0"
            ),
            4,
        )
        for table in (
            "belief_current_claim_edges",
            "belief_history_claim_edges",
            "belief_current_unresolved_claims",
            "belief_history_unresolved_claims",
            "belief_history_validator_snapshots",
        ):
            table_source = self.source.split(f"CREATE TABLE engram.{table}", 1)[1].split(
                ");", 1
            )[0]
            self.assertIn(
                "belief_contract_version smallint NOT NULL DEFAULT 1",
                table_source,
            )
        self.assertIn("trusted temporary compatibility seam", self.source)

    def test_migration_is_bound_by_the_canonical_manifest(self) -> None:
        entries = {
            name: checksum
            for checksum, name in (
                line.split("  ", 1)
                for line in MANIFEST.read_text(encoding="utf-8").splitlines()
            )
        }
        expected = hashlib.sha256(MIGRATION.read_bytes()).hexdigest()
        self.assertEqual(entries.get(MIGRATION.name), expected)

    def test_root_lint_and_test_gates_run_the_schema_contract(self) -> None:
        command = "python3 tests/belief_projection_schema_contract.py"
        for script in (ROOT / "scripts" / "lint.sh", ROOT / "scripts" / "test.sh"):
            self.assertIn(command, script.read_text(encoding="utf-8"))

    def test_current_v1_retains_exact_key_values_artifacts_and_time(self) -> None:
        for column in (
            "stable_belief_key_bytes bytea",
            "stable_belief_key_sha256 bytea",
            "selected_value_protobuf bytea",
            "selected_value_sha256 bytea",
            "alternative_value_protobufs bytea[] NOT NULL DEFAULT ARRAY[]::bytea[]",
            "alternative_value_sha256s bytea[] NOT NULL DEFAULT ARRAY[]::bytea[]",
            "canonical_v1_bytes bytea",
            "canonical_v1_sha256 bytea",
            "projection_input_sha256 bytea",
            "projection_output_sha256 bytea",
            "projection_revision bigint",
            "latest_belief_history_id uuid",
            "projection_artifact_name text",
            "projection_artifact_sha256 bytea",
            "adjudicator_artifact_name text",
            "adjudicator_artifact_sha256 bytea",
            "valid_from_seconds bigint",
            "valid_from_nanos integer",
            "valid_until_seconds bigint",
            "valid_until_nanos integer",
            "scope_valid_from_seconds bigint",
            "scope_valid_from_nanos integer",
            "scope_valid_until_seconds bigint",
            "scope_valid_until_nanos integer",
            "evaluated_at_seconds bigint",
            "evaluated_at_nanos integer",
            "computed_at_seconds bigint",
            "computed_at_nanos integer",
            "expected_supporting_claim_count integer",
            "expected_contradicting_claim_count integer",
            "expected_unresolved_claim_count integer",
            "expected_claim_edge_count integer",
            "expected_validator_snapshot_count integer",
            "lineage_manifest_sha256 bytea",
        ):
            self.assertIn(column, self.source)

        for constraint in (
            "beliefs_current_v1_exact_contract_check",
            "beliefs_current_v1_value_contract_check",
            "beliefs_current_v1_valid_time_check",
            "beliefs_current_v1_scope_time_check",
            "beliefs_current_v1_evaluated_time_check",
            "beliefs_current_v1_computed_time_check",
            "beliefs_current_v1_lineage_counts_check",
        ):
            self.assertIn(constraint, self.source)
        self.assertIn(
            "stable_belief_key_sha256 = public.digest(stable_belief_key_bytes, 'sha256')",
            self.source,
        )
        self.assertIn(
            "canonical_v1_sha256 = public.digest(canonical_v1_bytes, 'sha256')",
            self.source,
        )
        self.assertIn("projection_output_sha256 = canonical_v1_sha256", self.source)
        self.assertIn("engram.bounded_canonical_byte_values(", self.source)
        self.assertIn("engram.protobuf_timestamp_projection(", self.source)
        self.assertIn("engram.protobuf_timestamp_upper_projection(", self.source)
        self.assertIn("probability NOT IN (", self.source)

    def test_current_exact_key_uniqueness_is_collision_safe(self) -> None:
        self.assertIn(
            "CREATE UNIQUE INDEX beliefs_current_v1_exact_key_unique",
            self.source,
        )
        self.assertIn(
            "stable_belief_key_sha256, stable_belief_key_bytes",
            " ".join(self.source.split()),
        )
        self.assertIn("WHERE belief_contract_version = 1", self.source)

    def test_disputed_beliefs_retain_alternatives_without_a_selected_value(self) -> None:
        self.assertGreaterEqual(self.source.count("status = 'DISPUTED'"), 2)
        self.assertGreaterEqual(
            self.source.count("cardinality(alternative_value_protobufs) > 0"),
            2,
        )

    def test_v1_required_fields_cannot_pass_checks_as_sql_null(self) -> None:
        for expression in (
            "projection_output_sha256 IS NOT NULL",
            "valid_from_seconds IS NOT NULL",
            "valid_from_nanos IS NOT NULL",
            "computed_at_seconds IS NOT NULL",
            "computed_at_nanos IS NOT NULL",
            "expected_supporting_claim_count IS NOT NULL",
            "expected_contradicting_claim_count IS NOT NULL",
            "expected_unresolved_claim_count IS NOT NULL",
            "expected_claim_edge_count IS NOT NULL",
            "expected_validator_snapshot_count IS NOT NULL",
        ):
            self.assertGreaterEqual(self.source.count(expression), 2, expression)
        self.assertIn("status IS NOT NULL", self.source)
        self.assertIn("probability IS NOT NULL", self.source)

    def test_history_v1_is_an_exact_idempotent_revision_snapshot(self) -> None:
        history_columns = (
            "stable_belief_key_bytes bytea",
            "stable_belief_key_sha256 bytea",
            "selected_value_protobuf bytea",
            "selected_value_sha256 bytea",
            "alternative_value_protobufs bytea[] NOT NULL DEFAULT ARRAY[]::bytea[]",
            "alternative_value_sha256s bytea[] NOT NULL DEFAULT ARRAY[]::bytea[]",
            "canonical_v1_bytes bytea",
            "canonical_v1_sha256 bytea",
            "projection_input_sha256 bytea",
            "projection_output_sha256 bytea",
            "projection_revision bigint",
            "projection_artifact_name text",
            "projection_artifact_sha256 bytea",
            "adjudicator_version text",
            "adjudicator_artifact_name text",
            "adjudicator_artifact_sha256 bytea",
            "valid_from_seconds bigint",
            "valid_from_nanos integer",
            "valid_until_seconds bigint",
            "valid_until_nanos integer",
            "scope_valid_from_seconds bigint",
            "scope_valid_from_nanos integer",
            "scope_valid_until_seconds bigint",
            "scope_valid_until_nanos integer",
            "evaluated_at_seconds bigint",
            "evaluated_at_nanos integer",
            "computed_at_seconds bigint",
            "computed_at_nanos integer",
            "recorded_at_seconds bigint",
            "recorded_at_nanos integer",
            "expected_supporting_claim_count integer",
            "expected_contradicting_claim_count integer",
            "expected_unresolved_claim_count integer",
            "expected_claim_edge_count integer",
            "expected_validator_snapshot_count integer",
            "lineage_manifest_sha256 bytea",
        )
        history_source = self.source.split(
            "ALTER TABLE engram.belief_history", 1
        )[1]
        for column in history_columns:
            self.assertIn(column, history_source)
        for constraint in (
            "belief_history_v1_exact_contract_check",
            "belief_history_v1_value_contract_check",
            "belief_history_v1_valid_time_check",
            "belief_history_v1_scope_time_check",
            "belief_history_v1_evaluated_time_check",
            "belief_history_v1_computed_time_check",
            "belief_history_v1_recorded_time_check",
            "belief_history_v1_lineage_counts_check",
        ):
            self.assertIn(constraint, history_source)
        self.assertIn(
            "CREATE UNIQUE INDEX belief_history_v1_revision_unique",
            self.source,
        )
        normalized = " ".join(self.source.split())
        self.assertIn(
            "tenant_id, site_id, belief_id, projection_revision",
            normalized,
        )
        self.assertIn("CREATE FUNCTION engram.stamp_belief_history_recorded_at()", self.source)
        self.assertIn("NEW.recorded_at := recorded_clock", self.source)
        self.assertIn("NEW.recorded_at_seconds := floor(recorded_epoch)::bigint", self.source)
        self.assertIn("CREATE TRIGGER stamp_belief_history_recorded_at", self.source)
        self.assertNotIn("projection_artifact_id", self.source)
        self.assertNotIn("adjudicator_artifact_id", self.source)

    def test_history_retains_complete_projection_input_bytes(self) -> None:
        current_source = self.source.split(
            "ALTER TABLE engram.beliefs_current", 1
        )[1].split("-- History retains", 1)[0]
        history_source = self.source.split("-- History retains", 1)[1]
        exact_history_contract = history_source.split(
            "ADD CONSTRAINT belief_history_v1_value_contract_check", 1
        )[0]
        self.assertNotIn("projection_input_v1_bytes", current_source)
        self.assertIn("ADD COLUMN projection_input_v1_bytes bytea", history_source)
        self.assertIn("projection_input_v1_bytes IS NULL", exact_history_contract)
        self.assertIn("projection_input_v1_bytes IS NOT NULL", exact_history_contract)
        self.assertIn(
            "octet_length(projection_input_v1_bytes) BETWEEN 1 AND 4194304",
            exact_history_contract,
        )
        self.assertIn(
            "projection_input_sha256 = public.digest( "
            "projection_input_v1_bytes, 'sha256' )",
            " ".join(exact_history_contract.split()),
        )

    def test_history_requires_a_positive_manifest_bound_replay_claim_count(self) -> None:
        history_source = self.source.split("-- History retains", 1)[1]
        exact_history_contract = history_source.split(
            "ADD CONSTRAINT belief_history_v1_value_contract_check", 1
        )[0]
        verifier = self.source.split(
            "CREATE FUNCTION engram.verify_belief_projection_revision()", 1
        )[1].split("CREATE CONSTRAINT TRIGGER verify_belief_projection_revision", 1)[0]

        self.assertIn("ADD COLUMN replay_input_claim_count integer", history_source)
        self.assertIn("replay_input_claim_count IS NULL", exact_history_contract)
        self.assertIn("replay_input_claim_count IS NOT NULL", exact_history_contract)
        self.assertIn("replay_input_claim_count BETWEEN 1 AND 256", exact_history_contract)
        normalized_verifier = " ".join(verifier.split())
        self.assertIn(
            "candidate_history_row.snapshot #> "
            "'{replay_input_manifest,counts,claims}' IS DISTINCT FROM "
            "to_jsonb( candidate_history_row.replay_input_claim_count )",
            normalized_verifier,
        )
        self.assertIn(
            "jsonb_array_length( candidate_history_row.snapshot #> "
            "'{replay_input_manifest,claims}' ) IS DISTINCT FROM "
            "candidate_history_row.replay_input_claim_count",
            normalized_verifier,
        )
        self.assertNotIn("expected_supporting_claim_count BETWEEN 1", self.source)
        self.assertNotIn("expected_unresolved_claim_count BETWEEN 1", self.source)

    def test_history_points_to_typed_complete_replay_input_membership(self) -> None:
        normalized = " ".join(self.source.split())
        for column, bound in (
            ("replay_input_claim_count", "BETWEEN 1 AND 256"),
            ("replay_input_edge_count", "BETWEEN 0 AND 1024"),
            ("replay_input_validator_count", "BETWEEN 0 AND 4096"),
        ):
            self.assertIn(f"ADD COLUMN {column} integer", self.source)
            self.assertIn(f"{column} IS NULL", self.source)
            self.assertIn(f"{column} IS NOT NULL", self.source)
            self.assertIn(f"{column} {bound}", self.source)

        replay_tables = (
            "belief_history_replay_claims",
            "belief_history_replay_claim_edges",
            "belief_history_replay_validators",
        )
        for table in replay_tables:
            self.assertIn(f"CREATE TABLE engram.{table}", self.source)
            self.assertIn(f"ALTER TABLE engram.{table} ENABLE ROW LEVEL SECURITY", self.source)
            self.assertIn(f"ALTER TABLE engram.{table} FORCE ROW LEVEL SECURITY", self.source)
            self.assertIn(f"REVOKE ALL ON engram.{table} FROM PUBLIC", self.source)
            self.assertIn(f"GRANT SELECT, INSERT ON engram.{table} TO engram_app", self.source)
            self.assertIn(f"GRANT SELECT ON engram.{table} TO engram_readonly", self.source)
            table_contract = " ".join(
                self.source.split(f"CREATE TABLE engram.{table}", 1)[1]
                .split("\n);\n", 1)[0]
                .split()
            )
            self.assertIn(
                "FOREIGN KEY ( tenant_id, site_id, belief_history_id, belief_id, "
                "projection_revision, belief_contract_version, purpose_scope ) "
                "REFERENCES engram.belief_history ( tenant_id, site_id, "
                "belief_history_id, belief_id, projection_revision, "
                "belief_contract_version, purpose_scope ) DEFERRABLE INITIALLY DEFERRED",
                table_contract,
            )
            self.assertIn(
                f"AFTER INSERT ON engram.{table}",
                self.source.split(
                    "CREATE CONSTRAINT TRIGGER verify_belief_projection_revision", 1
                )[1],
            )

        append_only = self.source.split("DO $append_only_guards$", 1)[1].split(
            "$append_only_guards$;", 1
        )[0]
        for table in replay_tables:
            self.assertIn(f"'{table}'", append_only)

        self.assertIn("claims_replay_identity_unique", self.source)
        self.assertIn("claim_edges_replay_identity_unique", self.source)
        self.assertIn("belief_history_v1_replay_parent_unique", self.source)
        self.assertIn(
            "FOREIGN KEY ( tenant_id, site_id, claim_id, claim_contract_version, purpose_scope ) "
            "REFERENCES engram.claims ( tenant_id, site_id, claim_id, "
            "claim_contract_version, purpose_scope )",
            normalized,
        )
        self.assertIn(
            "FOREIGN KEY ( tenant_id, site_id, edge_id, claim_edge_contract_version, "
            "purpose_scope ) REFERENCES engram.claim_edges ( tenant_id, site_id, edge_id, "
            "claim_edge_contract_version, purpose_scope )",
            normalized,
        )
        for validator_field in (
            "validation_target_bytes bytea NOT NULL",
            "evaluated_at_seconds bigint NOT NULL",
            "evaluated_at_nanos integer NOT NULL",
            "canonical_result_bytes bytea NOT NULL",
            "validator_input_sha256 bytea NOT NULL",
        ):
            self.assertIn(validator_field, self.source)

        verifier = self.source.split(
            "CREATE FUNCTION engram.verify_belief_projection_revision()", 1
        )[1].split("CREATE CONSTRAINT TRIGGER verify_belief_projection_revision", 1)[0]
        for table, count in (
            ("belief_history_replay_claims", "replay_claim_count"),
            ("belief_history_replay_claim_edges", "replay_edge_count"),
            ("belief_history_replay_validators", "replay_validator_count"),
        ):
            self.assertIn(f"FROM engram.{table}", verifier)
            self.assertIn(f"INTO {count}", verifier)
        self.assertIn("replay Claim membership does not match declared count", verifier)
        self.assertIn("replay Edge membership does not match declared count", verifier)
        self.assertIn("replay validator membership does not match declared count", verifier)

    def test_typed_replay_membership_is_relationally_closed(self) -> None:
        normalized = " ".join(self.source.split())
        self.assertGreaterEqual(
            self.source.count(
                "ADD COLUMN visibility_groups text[] NOT NULL DEFAULT ARRAY[]::text[]"
            ),
            2,
        )
        self.assertEqual(self.source.count("ADD COLUMN projection_profile text"), 2)
        self.assertGreaterEqual(self.source.count("projection_profile IS NULL"), 2)
        self.assertGreaterEqual(
            self.source.count("projection_profile = 'OWNED_BY_V1'"), 2
        )
        for history_target_field in (
            "ADD COLUMN subject_entity_id uuid",
            "ADD COLUMN predicate text",
            "ADD COLUMN organization_scope_id uuid",
            "ADD COLUMN household_scope_id uuid",
            "ADD COLUMN user_scope_id uuid",
            "ADD COLUMN robot_scope_id uuid",
            "ADD COLUMN task_scope_id uuid",
            "ADD COLUMN privacy_class engram.privacy_class",
        ):
            self.assertIn(history_target_field, self.source)

        replay_validator = " ".join(
            self.source.split(
                "CREATE TABLE engram.belief_history_replay_validators", 1
            )[1]
            .split("\n);\n", 1)[0]
            .split()
        )
        for target_field in (
            "validation_target_kind text NOT NULL",
            "target_claim_id uuid NOT NULL",
            "second_target_claim_id uuid",
            "relation_edge_id uuid",
        ):
            self.assertIn(target_field, replay_validator)
        for member_id, table, source_id in (
            ("target_claim_id", "belief_history_replay_claims", "claim_id"),
            ("second_target_claim_id", "belief_history_replay_claims", "claim_id"),
            ("relation_edge_id", "belief_history_replay_claim_edges", "edge_id"),
        ):
            self.assertIn(
                f"FOREIGN KEY ( tenant_id, site_id, belief_history_id, {member_id} ) "
                f"REFERENCES engram.{table} ( tenant_id, site_id, "
                f"belief_history_id, {source_id} )",
                replay_validator,
            )
        self.assertIn("validation_target_kind = 'CLAIM'", replay_validator)
        self.assertIn("validation_target_kind = 'CLAIM_PAIR'", replay_validator)
        self.assertIn("target_claim_id < second_target_claim_id", replay_validator)
        for kind in (
            "'SCHEMA'",
            "'SIGNATURE'",
            "'SOURCE_REGISTRATION'",
            "'EXPIRY'",
            "validator_kind = 'EXACT_CONTRADICTION'",
            "validator_kind = 'SIMPLE_TEMPORAL'",
        ):
            self.assertIn(kind, replay_validator)

        verifier = normalized.split(
            "CREATE FUNCTION engram.verify_belief_projection_revision()", 1
        )[1].split("CREATE CONSTRAINT TRIGGER verify_belief_projection_revision", 1)[0]
        for source_field in (
            "source_claim.subject_entity_id",
            "source_claim.predicate",
            "source_claim.organization_scope_id",
            "source_claim.household_scope_id",
            "source_claim.user_scope_id",
            "source_claim.robot_scope_id",
            "source_claim.task_scope_id",
            "source_claim.scope_valid_from_seconds",
            "source_claim.scope_valid_from_nanos",
            "source_claim.scope_valid_until_seconds",
            "source_claim.scope_valid_until_nanos",
            "source_claim.visibility_groups",
            "source_claim.privacy_class",
            "source_claim.value_kind",
            "source_claim.unit",
        ):
            self.assertIn(source_field, verifier)
        self.assertIn("replay Claim does not match Belief target", verifier)
        self.assertIn(
            "history revision target differs from current Belief identity", verifier
        )
        self.assertIn("source_edge.from_claim_id", verifier)
        self.assertIn("source_edge.to_claim_id", verifier)
        self.assertIn("replay Edge endpoints are absent from replay Claims", verifier)
        self.assertIn("replay_validator.evaluated_at_seconds", verifier)
        self.assertIn("replay_validator.evaluated_at_nanos", verifier)
        self.assertIn(
            "replay validator evaluation time differs from revision", verifier
        )
        self.assertIn("replay_validator.relation_edge_id", verifier)
        self.assertIn("replay_validator.target_claim_id", verifier)
        self.assertIn("replay_validator.second_target_claim_id", verifier)
        self.assertIn("source_edge.edge_kind <> 'CONTRADICTS'", verifier)
        self.assertIn(
            "replay validator relation does not match target pair", verifier
        )
        for target_field in (
            "subject_entity_id",
            "predicate",
            "organization_scope_id",
            "household_scope_id",
            "user_scope_id",
            "robot_scope_id",
            "task_scope_id",
            "visibility_groups",
            "privacy_class",
            "projection_profile",
        ):
            self.assertIn(f"current_row.{target_field}", verifier)
            self.assertIn(f"latest_history_row.{target_field}", verifier)

        immutable_guard = normalized.split(
            "CREATE FUNCTION engram.reject_v1_belief_key_projection_rewrite()", 1
        )[1].split("CREATE TRIGGER reject_v1_belief_key_projection_rewrite", 1)[0]
        self.assertIn(
            "OLD.visibility_groups IS DISTINCT FROM NEW.visibility_groups",
            immutable_guard,
        )
        self.assertIn(
            "OLD.projection_profile IS DISTINCT FROM NEW.projection_profile",
            immutable_guard,
        )
        update_grant = normalized.split("GRANT UPDATE (", 1)[1].split(
            ") ON engram.beliefs_current TO engram_app", 1
        )[0]
        self.assertIn("visibility_groups", update_grant)

    def test_current_row_is_bound_to_an_exact_history_identity(self) -> None:
        self.assertIn(
            "ADD CONSTRAINT beliefs_current_latest_history_fk",
            self.source,
        )
        self.assertIn(
            "REFERENCES engram.belief_history ( tenant_id, site_id, belief_history_id, belief_id )",
            " ".join(self.source.split()),
        )

    def test_claim_and_edge_lineage_is_versioned_for_current_and_history(self) -> None:
        for table in (
            "belief_current_claims",
            "belief_history_claims",
        ):
            self.assertIn(f"ALTER TABLE engram.{table}", self.source)
        for column in (
            "belief_history_id uuid",
            "belief_id uuid",
            "projection_revision bigint",
        ):
            self.assertIn(column, self.source)
        for table in (
            "belief_current_claim_edges",
            "belief_history_claim_edges",
            "belief_current_unresolved_claims",
            "belief_history_unresolved_claims",
        ):
            self.assertIn(f"CREATE TABLE engram.{table}", self.source)
            self.assertIn(f"{table}_v1_contract_check", self.source)
        self.assertIn("edge_id uuid NOT NULL", self.source)
        self.assertIn("CREATE FUNCTION engram.require_belief_lineage_source_v1()", self.source)
        self.assertIn("source_claim.claim_contract_version = 1", self.source)
        self.assertIn("source_edge.claim_edge_contract_version = 1", self.source)

    def test_shared_claim_lineage_version_matches_visible_parent(self) -> None:
        guard = self.source.split(
            "CREATE FUNCTION engram.require_belief_lineage_source_v1()", 1
        )[1].split("CREATE TRIGGER require_belief_current_claim_source_v1", 1)[0]
        for parent_lookup in (
            "parent_belief.tenant_id = NEW.tenant_id",
            "parent_belief.site_id = NEW.site_id",
            "parent_belief.belief_id = NEW.belief_id",
            "parent_belief.belief_contract_version = NEW.belief_contract_version",
            "parent_history.tenant_id = NEW.tenant_id",
            "parent_history.site_id = NEW.site_id",
            "parent_history.belief_history_id = NEW.belief_history_id",
            "parent_history.belief_contract_version = NEW.belief_contract_version",
        ):
            self.assertIn(parent_lookup, guard)
        self.assertIn("IF NOT lineage_parent_visible THEN", guard)
        self.assertIn("Belief lineage parent is unavailable", guard)
        self.assertNotIn("SECURITY DEFINER", guard)

    def test_validator_snapshots_retain_exact_target_and_result_identity(self) -> None:
        self.assertIn(
            "CREATE TABLE engram.belief_history_validator_snapshots",
            self.source,
        )
        for column in (
            "validator_kind text NOT NULL",
            "validation_target_bytes bytea NOT NULL",
            "validation_target_sha256 bytea NOT NULL",
            "validator_contract_version smallint NOT NULL",
            "validator_version text NOT NULL",
            "verdict text NOT NULL",
            "reason_codes text[] NOT NULL",
            "canonical_result_bytes bytea NOT NULL",
            "canonical_result_sha256 bytea NOT NULL",
            "validator_input_sha256 bytea NOT NULL",
        ):
            self.assertIn(column, self.source)
        self.assertIn(
            "validation_target_sha256 = public.digest(validation_target_bytes, 'sha256')",
            self.source,
        )
        self.assertIn(
            "canonical_result_sha256 = public.digest(canonical_result_bytes, 'sha256')",
            self.source,
        )
        self.assertIn("validator_contract_version = 0", self.source)
        self.assertIn("verdict IN ('SUPPORT', 'CONTRADICT', 'UNKNOWN')", self.source)
        self.assertNotIn(
            "verdict IN ('SUPPORT', 'CONTRADICT', 'UNKNOWN', 'ERROR')",
            self.source,
        )
        normalized = " ".join(self.source.split())
        self.assertIn(
            "belief_history_id, validator_kind, validation_target_sha256, validation_target_bytes",
            normalized,
        )
        self.assertIn("engram.bounded_unique_ascii_tokens(", self.source)

    def test_deferred_guard_reconciles_zero_capable_exact_lineage(self) -> None:
        self.assertIn(
            "CREATE FUNCTION engram.verify_belief_projection_revision()",
            self.source,
        )
        for expected in (
            "expected_supporting_claim_count",
            "expected_contradicting_claim_count",
            "expected_unresolved_claim_count",
            "expected_claim_edge_count",
            "expected_validator_snapshot_count",
        ):
            self.assertIn(expected, self.source)
        self.assertIn("count(*) FILTER (WHERE relationship = 'SUPPORTS')", self.source)
        self.assertIn("count(*) FILTER (WHERE relationship = 'CONTRADICTS')", self.source)
        self.assertIn("current and history unresolved Claim lineage sets differ", self.source)
        self.assertIn("EXCEPT", self.source)
        self.assertIn("CREATE CONSTRAINT TRIGGER verify_belief_projection_revision", self.source)
        self.assertIn("DEFERRABLE INITIALLY DEFERRED", self.source)
        self.assertIn("v1 Belief history requires a current projection", self.source)
        self.assertNotIn("expected_supporting_claim_count > 0", self.source)
        self.assertNotIn("expected_validator_snapshot_count > 0", self.source)

    def test_deferred_guard_rejects_v1_history_attached_to_a_v0_current(self) -> None:
        verifier = self.source.split(
            "CREATE FUNCTION engram.verify_belief_projection_revision()", 1
        )[1].split("CREATE CONSTRAINT TRIGGER verify_belief_projection_revision", 1)[0]
        legacy_parent_branch = verifier.split(
            "IF current_row.belief_contract_version = 0 THEN", 1
        )[1].split("END IF;", 1)[0]

        self.assertIn("FROM engram.belief_history AS incompatible_history", legacy_parent_branch)
        self.assertIn(
            "incompatible_history.belief_contract_version = 1",
            legacy_parent_branch,
        )
        self.assertIn("v1 Belief history requires a v1 current projection", legacy_parent_branch)

    def test_deferred_guard_binds_every_lineage_scope_to_its_parent(self) -> None:
        history_scope_checks = (
            "history_claim.purpose_scope IS DISTINCT FROM "
            "candidate_history_row.purpose_scope",
            "unresolved_claim.purpose_scope IS DISTINCT FROM "
            "candidate_history_row.purpose_scope",
            "history_edge.purpose_scope IS DISTINCT FROM "
            "candidate_history_row.purpose_scope",
            "validator_snapshot.purpose_scope IS DISTINCT FROM "
            "candidate_history_row.purpose_scope",
        )
        current_scope_checks = (
            "current_claim.purpose_scope IS DISTINCT FROM current_row.purpose_scope",
            "current_unresolved.purpose_scope IS DISTINCT FROM current_row.purpose_scope",
            "current_edge.purpose_scope IS DISTINCT FROM current_row.purpose_scope",
        )
        for check in history_scope_checks + current_scope_checks:
            self.assertIn(check, self.source)
        self.assertIn(
            "current_row.purpose_scope IS DISTINCT FROM "
            "latest_history_row.purpose_scope",
            self.source,
        )
        self.assertIn("Belief history lineage purpose Scope differs", self.source)
        self.assertIn("current v1 Belief lineage purpose Scope differs", self.source)

    def test_application_must_advance_the_current_projection_revision(self) -> None:
        guard = self.source.split(
            "CREATE FUNCTION engram.reject_v1_belief_key_projection_rewrite()", 1
        )[1].split("CREATE TRIGGER reject_v1_belief_key_projection_rewrite", 1)[0]
        self.assertIn("current_user = 'engram_app'", guard)
        self.assertIn("NEW.projection_revision <= OLD.projection_revision", guard)
        self.assertIn("v1 current Belief revision must advance", guard)

    def test_evaluation_time_is_exact_revision_state_and_never_regresses(self) -> None:
        for expression in (
            "evaluated_at_seconds IS NULL",
            "evaluated_at_nanos IS NULL",
            "evaluated_at_seconds IS NOT NULL",
            "evaluated_at_nanos IS NOT NULL",
            "evaluated_at_seconds BETWEEN -62135596800 AND 253402300799",
            "evaluated_at_nanos BETWEEN 0 AND 999999999",
        ):
            self.assertGreaterEqual(self.source.count(expression), 2, expression)
        self.assertIn("current_row.evaluated_at_seconds", self.source)
        self.assertIn("current_row.evaluated_at_nanos", self.source)
        self.assertIn("latest_history_row.evaluated_at_seconds", self.source)
        self.assertIn("latest_history_row.evaluated_at_nanos", self.source)
        guard = self.source.split(
            "CREATE FUNCTION engram.reject_v1_belief_key_projection_rewrite()", 1
        )[1].split("CREATE TRIGGER reject_v1_belief_key_projection_rewrite", 1)[0]
        self.assertIn(
            "(NEW.evaluated_at_seconds, NEW.evaluated_at_nanos) < "
            "(OLD.evaluated_at_seconds, OLD.evaluated_at_nanos)",
            " ".join(guard.split()),
        )
        self.assertNotIn(
            "(NEW.evaluated_at_seconds, NEW.evaluated_at_nanos) <=",
            " ".join(guard.split()),
        )
        self.assertIn("v1 current Belief evaluation time cannot regress", guard)

    def test_deferred_starter_fields_are_frozen_and_revision_bound(self) -> None:
        history_source = self.source.split(
            "ALTER TABLE engram.belief_history", 1
        )[1]
        for column in (
            "independent_evidence_count bigint NOT NULL DEFAULT 0",
            "actionability_summary jsonb NOT NULL DEFAULT '{}'::jsonb",
        ):
            self.assertIn(column, history_source)
        for constraint in (
            "beliefs_current_v1_deferred_fields_check",
            "belief_history_v1_deferred_fields_check",
        ):
            self.assertIn(constraint, self.source)
        self.assertGreaterEqual(self.source.count("independent_evidence_count = 0"), 2)
        self.assertGreaterEqual(
            self.source.count("actionability_summary = '{}'::jsonb"), 2
        )
        self.assertIn("current_row.independent_evidence_count", self.source)
        self.assertIn("latest_history_row.independent_evidence_count", self.source)
        self.assertIn("current_row.actionability_summary", self.source)
        self.assertIn("latest_history_row.actionability_summary", self.source)

    def test_history_insert_atomically_emits_an_exact_projection_outbox_row(self) -> None:
        self.assertIn("CREATE TABLE engram.belief_projection_outbox", self.source)
        for column in (
            "outbox_sequence bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY",
            "belief_history_id uuid NOT NULL",
            "projection_revision bigint NOT NULL",
            "projection_output_sha256 bytea NOT NULL",
            "enqueued_at timestamptz NOT NULL",
            "enqueued_at_seconds bigint NOT NULL",
            "enqueued_at_nanos integer NOT NULL",
        ):
            self.assertIn(column, self.source)
        self.assertIn("CREATE FUNCTION engram.enqueue_belief_projection_outbox()", self.source)
        self.assertIn("IF NEW.belief_contract_version = 1 THEN", self.source)
        self.assertIn("enqueued_clock := clock_timestamp()", self.source)
        self.assertIn("CREATE TRIGGER enqueue_belief_projection_outbox", self.source)
        self.assertIn("AFTER INSERT ON engram.belief_history", self.source)
        self.assertIn("SECURITY DEFINER", self.source)

    def test_new_projection_tables_are_tenant_scoped_and_least_privilege(self) -> None:
        for table in (
            "belief_current_claim_edges",
            "belief_history_claim_edges",
            "belief_current_unresolved_claims",
            "belief_history_unresolved_claims",
            "belief_history_validator_snapshots",
            "belief_projection_outbox",
        ):
            self.assertIn(
                f"ALTER TABLE engram.{table} ENABLE ROW LEVEL SECURITY",
                self.source,
            )
            self.assertIn(
                f"ALTER TABLE engram.{table} FORCE ROW LEVEL SECURITY",
                self.source,
            )
            self.assertIn(f"REVOKE ALL ON engram.{table} FROM PUBLIC", self.source)
        self.assertIn("engram.context_matches(tenant_id, site_id, purpose_scope)", self.source)
        self.assertIn(
            "GRANT SELECT ON engram.belief_projection_outbox TO engram_app",
            self.source,
        )
        self.assertNotIn(
            "GRANT INSERT ON engram.belief_projection_outbox TO engram_app",
            self.source,
        )
        self.assertIn(
            "REVOKE ALL ON SEQUENCE engram.belief_projection_outbox_outbox_sequence_seq",
            " ".join(self.source.split()),
        )
        self.assertIn("reject_immutable_mutation", self.source)

    def test_v1_key_scope_and_rls_projections_are_immutable(self) -> None:
        self.assertIn(
            "CREATE FUNCTION engram.reject_v1_belief_key_projection_rewrite()",
            self.source,
        )
        for field in (
            "stable_belief_key_bytes",
            "stable_belief_key_sha256",
            "organization_scope_id",
            "household_scope_id",
            "user_scope_id",
            "robot_scope_id",
            "task_scope_id",
            "purpose_scope",
            "scope_time",
            "scope_valid_from_seconds",
            "scope_valid_from_nanos",
            "scope_valid_until_seconds",
            "scope_valid_until_nanos",
            "privacy_class",
        ):
            self.assertIn(f"OLD.{field} IS DISTINCT FROM NEW.{field}", self.source)
        self.assertIn("IF OLD.belief_contract_version = 1", self.source)


if __name__ == "__main__":
    unittest.main(verbosity=2)
