#!/usr/bin/env python3
"""Pin the additive M2-001 entity-registry persistence contract."""

from __future__ import annotations

from hashlib import sha256
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1]
MIGRATION = ROOT / "db/migrations/0010_entity_registry.sql"
MANIFEST = ROOT / "db/migrations/manifest.sha256"
SECURITY_CONTRACT = ROOT / "tests/database_security.sql"

HISTORY_TABLES = (
    "identity_hypotheses",
    "identity_hypothesis_candidates",
    "identity_hypothesis_evidence_segments",
    "entity_merges",
    "entity_merge_sources",
    "entity_merge_evidence_segments",
    "entity_merge_affected_claims",
    "entity_splits",
    "entity_split_targets",
    "entity_split_evidence_segments",
    "entity_split_affected_claims",
)


class EntityRegistrySchemaContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.source = MIGRATION.read_text(encoding="utf-8")

    def test_history_is_normalized_scoped_and_append_only(self) -> None:
        for table in HISTORY_TABLES:
            self.assertIn(f"CREATE TABLE engram.{table}", self.source)
            self.assertIn(
                f"ALTER TABLE engram.{table} ENABLE ROW LEVEL SECURITY",
                self.source,
            )
            self.assertIn(
                f"ALTER TABLE engram.{table} FORCE ROW LEVEL SECURITY",
                self.source,
            )
            self.assertIn(f"REVOKE ALL ON engram.{table} FROM PUBLIC", self.source)
            self.assertIn(
                f"GRANT SELECT, INSERT ON engram.{table} TO engram_app",
                self.source,
            )
            self.assertIn(
                f"GRANT SELECT ON engram.{table} TO engram_readonly", self.source
            )

        self.assertIn(
            "engram.context_matches(tenant_id, site_id, purpose_scope)",
            self.source,
        )
        self.assertIn(
            "EXECUTE FUNCTION engram.reject_immutable_mutation()", self.source
        )
        self.assertEqual(self.source.count("PRIMARY KEY DEFAULT uuidv7()"), 4)

    def test_hypotheses_preserve_ambiguity_and_observation_lineage(self) -> None:
        for field in (
            "observed_entity_id uuid NOT NULL",
            "observation_event_id uuid NOT NULL",
            "proposed_by_actor_id uuid NOT NULL",
            "status text NOT NULL",
            "probability_tolerance double precision NOT NULL",
            "automatic_merge_threshold double precision NOT NULL",
            "automatic_merge_tolerance double precision NOT NULL",
            "expected_candidate_count integer NOT NULL",
            "expected_evidence_segment_count integer NOT NULL",
            "candidate_entity_id uuid",
            "new_entity boolean NOT NULL DEFAULT false",
            "probability double precision NOT NULL",
        ):
            self.assertIn(field, self.source)

        self.assertIn(
            "num_nonnulls(candidate_entity_id, NULLIF(new_entity, false)) = 1",
            self.source,
        )
        self.assertIn("probability NOT IN (", self.source)
        self.assertIn("probability >= 0.0 AND probability <= 1.0", self.source)
        self.assertIn(
            "automatic_merge_threshold > 0.0\n"
            "        AND automatic_merge_threshold <= 1.0",
            self.source,
        )
        self.assertIn(
            "automatic_merge_tolerance >= 0.0\n"
            "        AND automatic_merge_tolerance <= 0.000001",
            self.source,
        )
        self.assertIn("identity_hypothesis_candidates_one_new_entity", self.source)
        self.assertIn("identity_hypothesis_candidates_known_entity_unique", self.source)
        self.assertIn(
            "CREATE FUNCTION engram.require_identity_hypothesis_candidates()",
            self.source,
        )
        self.assertIn(
            "FROM engram.identity_hypothesis_evidence_segments AS evidence",
            self.source,
        )
        for invariant in (
            "candidate_count <> NEW.expected_candidate_count",
            "evidence_count <> NEW.expected_evidence_segment_count",
            "new_entity_count <> 1",
            "self_candidate_count <> 0",
            "abs(probability_mass - 1.0) > NEW.probability_tolerance",
        ):
            self.assertIn(invariant, self.source)

    def test_merge_and_split_history_is_reversible_and_same_scope(self) -> None:
        for field in (
            "source_hypothesis_id uuid NOT NULL",
            "source_event_id uuid NOT NULL",
            "actor_id uuid NOT NULL",
            "confidence double precision NOT NULL",
            "merge_threshold double precision NOT NULL",
            "automatic_merge_tolerance double precision NOT NULL",
            "expected_source_count integer NOT NULL",
            "expected_target_count integer NOT NULL",
            "expected_evidence_segment_count integer NOT NULL",
            "expected_affected_claim_count integer NOT NULL",
            "source_entity_id uuid NOT NULL",
            "prior_status engram.entity_status NOT NULL",
            "target_entity_id uuid NOT NULL",
            "evidence_segment_id uuid NOT NULL",
            "claim_id uuid NOT NULL",
            "compensates_merge_id uuid NOT NULL",
        ):
            self.assertIn(field, self.source)

        self.assertIn("CHECK (source_entity_id <> target_entity_id)", self.source)
        self.assertIn(
            "UNIQUE (tenant_id, site_id, source_hypothesis_id)", self.source
        )
        self.assertIn(
            "CONSTRAINT entity_splits_one_compensation\n"
            "        UNIQUE (tenant_id, site_id, compensates_merge_id)",
            self.source,
        )
        self.assertIn(
            "merge_threshold > 0.0 AND merge_threshold <= 1.0", self.source
        )
        self.assertIn(
            "automatic_merge_tolerance >= 0.0\n"
            "        AND automatic_merge_tolerance <= 0.000001",
            self.source,
        )
        self.assertIn("CHECK (confidence >= merge_threshold)", self.source)
        self.assertIn(
            "CREATE FUNCTION engram.require_entity_merge_members()", self.source
        )
        self.assertIn(
            "CREATE FUNCTION engram.require_entity_split_members()", self.source
        )
        self.assertEqual(self.source.count("DEFERRABLE INITIALLY DEFERRED"), 3)
        self.assertIn(
            "REFERENCES engram.events (tenant_id, site_id, event_id)", self.source
        )
        self.assertIn(
            "REFERENCES engram.identity_hypotheses (",
            self.source,
        )
        self.assertIn(
            "REFERENCES engram.actors (tenant_id, site_id, actor_id)", self.source
        )
        self.assertIn(
            "REFERENCES engram.claims (tenant_id, site_id, claim_id)", self.source
        )
        self.assertIn("REFERENCES engram.evidence_segments (", self.source)
        self.assertIn("evidence_segment_id\n        )", self.source)

    def test_aggregate_members_are_locked_bounded_and_sealed(self) -> None:
        for function in (
            "guard_identity_hypothesis_member_append",
            "guard_entity_merge_member_append",
            "guard_entity_split_member_append",
        ):
            self.assertIn(f"CREATE FUNCTION engram.{function}()", self.source)
            function_source = self.source.split(
                f"CREATE FUNCTION engram.{function}()", 1
            )[1].split("$function$;", 1)[0]
            self.assertNotIn("SECURITY DEFINER", function_source)
            self.assertIn("SET search_path = pg_catalog", function_source)
            self.assertIn("pg_advisory_xact_lock", function_source)
            self.assertIn("hashtextextended", function_source)
            self.assertIn("engram.context_matches", function_source)
            self.assertIn("engram.current_tenant_id()", function_source)
            self.assertIn("engram.current_site_id()", function_source)
            self.assertIn("engram.current_purpose()", function_source)
            self.assertIn("purpose_scope IS DISTINCT FROM", function_source)
            self.assertIn(
                "existing_member_count >= expected_member_count", function_source
            )
            self.assertIn(
                f"REVOKE ALL ON FUNCTION engram.{function}()\n"
                "    FROM engram_app, engram_readonly",
                self.source,
            )
            self.assertIn(
                f"REVOKE ALL ON FUNCTION engram.{function}() FROM PUBLIC",
                self.source,
            )

        self.assertNotIn("CREATE POLICY engram_owner_registry_guard", self.source)

        for table in (
            "identity_hypothesis_candidates",
            "identity_hypothesis_evidence_segments",
            "entity_merge_sources",
            "entity_merge_evidence_segments",
            "entity_merge_affected_claims",
            "entity_split_targets",
            "entity_split_evidence_segments",
            "entity_split_affected_claims",
        ):
            self.assertIn(
                f"BEFORE INSERT ON engram.{table}",
                self.source,
            )

    def test_deferred_history_validation_pins_exact_semantics(self) -> None:
        merge_validation = self.source.split(
            "CREATE FUNCTION engram.require_entity_merge_members()", 1
        )[1].split("$function$;", 1)[0]
        for invariant in (
            "source_count <> NEW.expected_source_count",
            "evidence_count <> NEW.expected_evidence_segment_count",
            "affected_claim_count <> NEW.expected_affected_claim_count",
            "hypothesis_status <> 'UNRESOLVED'",
            "hypothesis_merge_threshold IS DISTINCT FROM NEW.merge_threshold",
            "hypothesis_merge_tolerance IS DISTINCT FROM NEW.automatic_merge_tolerance",
            "winner_probability < NEW.merge_threshold",
            "abs(candidate.probability - winner_probability)\n"
            "              <= NEW.automatic_merge_tolerance",
            "abs(NEW.confidence - winner_probability) > NEW.automatic_merge_tolerance",
            "competing_candidate_count <> 0",
            "observation_event_id = NEW.source_event_id",
            "source_entity_id IS DISTINCT FROM observed_entity_id",
            "current_claim_count <> NEW.expected_affected_claim_count",
        ):
            self.assertIn(invariant, merge_validation)
        self.assertNotIn(
            "hypothesis_tolerance IS DISTINCT FROM NEW.probability_tolerance",
            merge_validation,
        )
        self.assertNotIn("NEW.probability_tolerance", merge_validation)

        split_validation = self.source.split(
            "CREATE FUNCTION engram.require_entity_split_members()", 1
        )[1].split("$function$;", 1)[0]
        for invariant in (
            "target_count <> NEW.expected_target_count",
            "evidence_count <> NEW.expected_evidence_segment_count",
            "affected_claim_count <> NEW.expected_affected_claim_count",
            "merge_source_count <> NEW.expected_target_count",
            "mismatched_target_count <> 0",
            "mismatched_claim_count <> 0",
            "split_source_event_id = merge_source_event_id",
            "split_source_event_id = observation_event_id",
        ):
            self.assertIn(invariant, split_validation)

    def test_projection_and_claim_writes_require_visible_history_closure(self) -> None:
        for function in (
            "guard_entity_insert",
            "guard_entity_alias_insert",
            "guard_entity_registry_header_insert",
            "guard_entity_projection_transition",
            "guard_claim_entity_references",
        ):
            self.assertIn(f"CREATE FUNCTION engram.{function}()", self.source)
            self.assertIn(
                f"REVOKE ALL ON FUNCTION engram.{function}() FROM PUBLIC",
                self.source,
            )

        self.assertIn(
            "BEFORE INSERT ON engram.entities", self.source
        )
        self.assertIn(
            "BEFORE INSERT ON engram.entity_aliases", self.source
        )
        self.assertIn(
            "BEFORE INSERT ON engram.identity_hypotheses", self.source
        )
        self.assertIn("BEFORE INSERT ON engram.entity_merges", self.source)
        self.assertIn("BEFORE INSERT ON engram.entity_splits", self.source)
        self.assertIn(
            "BEFORE UPDATE OF status, merge_target_entity_id ON engram.entities",
            self.source,
        )
        self.assertIn("BEFORE INSERT ON engram.claims", self.source)
        for invariant in (
            "entity_status = 'MERGED'",
            "claim_purpose_scope <@ entity_purpose_scope",
            "matching_history_count <> 1",
            "OLD.status = 'MERGED' AND OLD.merge_target_entity_id IS NULL",
            "NEW.proposed_by_actor_id IS DISTINCT FROM engram.current_actor_id()",
            "NEW.actor_id IS DISTINCT FROM engram.current_actor_id()",
        ):
            self.assertIn(invariant, self.source)

        claim_guard = self.source.split(
            "CREATE FUNCTION engram.guard_claim_entity_references()", 1
        )[1].split("$function$;", 1)[0]
        self.assertIn("ORDER BY endpoint.entity_id", claim_guard)
        self.assertIn("FOR SHARE", claim_guard)
        self.assertNotIn("FOR KEY SHARE", claim_guard)
        self.assertLess(
            claim_guard.index("FOR SHARE"),
            claim_guard.index("SELECT entity.status::text"),
        )

    def test_raw_entity_alias_and_header_inserts_are_exactly_scoped(self) -> None:
        entity_guard = self.source.split(
            "CREATE FUNCTION engram.guard_entity_insert()", 1
        )[1].split("$function$;", 1)[0]
        for invariant in (
            "NEW.status NOT IN ('ACTIVE', 'UNRESOLVED')",
            "NEW.merge_target_entity_id IS NOT NULL",
            "NEW.retired_at IS NOT NULL",
            "NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]",
            "FROM engram.sites AS site",
            "NEW.purpose_scope <@ site_purpose_scope",
        ):
            self.assertIn(invariant, entity_guard)

        alias_guard = self.source.split(
            "CREATE FUNCTION engram.guard_entity_alias_insert()", 1
        )[1].split("$function$;", 1)[0]
        for invariant in (
            "NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]",
            "FROM engram.entities AS entity",
            "FROM engram.events AS event",
            "NEW.purpose_scope <@ entity_purpose_scope",
            "NEW.purpose_scope <@ event_purpose_scope",
        ):
            self.assertIn(invariant, alias_guard)

        for function in ("guard_entity_insert", "guard_entity_alias_insert"):
            self.assertIn(
                f"REVOKE ALL ON FUNCTION engram.{function}() FROM PUBLIC",
                self.source,
            )
            self.assertIn(
                f"REVOKE ALL ON FUNCTION engram.{function}()\n"
                "    FROM engram_app, engram_readonly",
                self.source,
            )

        header_guard = self.source.split(
            "CREATE FUNCTION engram.guard_entity_registry_header_insert()", 1
        )[1].split("$function$;", 1)[0]
        self.assertIn(
            "NEW.purpose_scope IS DISTINCT FROM ARRAY[engram.current_purpose()]",
            header_guard,
        )
        self.assertIn(
            "Legacy MERGED rows may lack\n-- a target",
            self.source,
        )

    def test_existing_claim_entity_scope_is_validated_outside_rls(self) -> None:
        validation_start = self.source.index(
            "LOCK TABLE engram.claims, engram.entities IN ACCESS EXCLUSIVE MODE"
        )
        trigger_start = self.source.index(
            "CREATE FUNCTION engram.guard_entity_registry_header_insert()"
        )
        validation = self.source[validation_start:trigger_start]
        for invariant in (
            "ALTER TABLE engram.claims NO FORCE ROW LEVEL SECURITY",
            "ALTER TABLE engram.entities NO FORCE ROW LEVEL SECURITY",
            "claim.purpose_scope <@ entity.purpose_scope",
            "claim.object_entity_id",
            "pre-existing Claim purpose exceeds referenced Entity purpose",
            "ALTER TABLE engram.claims FORCE ROW LEVEL SECURITY",
            "ALTER TABLE engram.entities FORCE ROW LEVEL SECURITY",
        ):
            self.assertIn(invariant, validation)

        self.assertLess(validation_start, trigger_start)
        self.assertLess(
            validation.index("NO FORCE ROW LEVEL SECURITY"),
            validation.index("pre-existing Claim purpose exceeds"),
        )
        self.assertLess(
            validation.index("pre-existing Claim purpose exceeds"),
            validation.rindex("FORCE ROW LEVEL SECURITY"),
        )

    def test_merge_target_is_a_same_site_current_projection(self) -> None:
        self.assertIn("ADD COLUMN merge_target_entity_id uuid", self.source)
        self.assertIn(
            "FOREIGN KEY (tenant_id, site_id, merge_target_entity_id)", self.source
        )
        self.assertIn("merge_target_entity_id IS NULL", self.source)
        self.assertIn("status = 'MERGED'", self.source)
        self.assertIn("merge_target_entity_id <> entity_id", self.source)
        self.assertIn(
            "GRANT UPDATE (merge_target_entity_id) ON engram.entities TO engram_app",
            self.source,
        )

    def test_manifest_receipt_matches_the_new_migration(self) -> None:
        digest = sha256(MIGRATION.read_bytes()).hexdigest()
        receipts = {
            name: recorded_digest
            for recorded_digest, name in (
                line.split("  ", maxsplit=1)
                for line in MANIFEST.read_text(encoding="utf-8").splitlines()
            )
        }
        self.assertEqual(receipts["0010_entity_registry.sql"], digest)

    def test_database_security_registers_exact_registry_privileges(self) -> None:
        security = SECURITY_CONTRACT.read_text(encoding="utf-8")
        for table in HISTORY_TABLES:
            self.assertIn(f"('{table}'),", security)
            self.assertIn(f"('{table}', 'INSERT')", security)

        self.assertIn("expected_readonly_table_privileges", security)
        self.assertIn("('entities', 'merge_target_entity_id')", security)
        for hostile_contract in (
            "entity-registry trigger functions must be fixed-path invokers",
            "entity-registry trigger functions must not be directly executable",
            "post-seal aggregate member append must fail",
            "claim purpose must remain within referenced Entity purpose",
            "projection transition without matching history must fail",
            "new targetless MERGED entity must fail",
            "EntityAlias hidden parent must fail",
            "registry headers must be exact single current purpose",
        ):
            self.assertIn(hostile_contract, security)
        self.assertNotIn("'Legacy targetless merge'", security)


if __name__ == "__main__":
    unittest.main()
