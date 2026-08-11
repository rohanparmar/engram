#!/usr/bin/env python3
"""Pin the additive M2-010 identity-resolution workflow contract."""

from __future__ import annotations

from hashlib import sha256
from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1]
MIGRATION = ROOT / "db/migrations/0017_identity_resolution_workflow.sql"
MANIFEST = ROOT / "db/migrations/manifest.sha256"
WORKFLOW = ROOT / "services/hub/src/identity/mod.rs"


class IdentityResolutionSchemaContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.source = MIGRATION.read_text(encoding="utf-8")
        cls.workflow = WORKFLOW.read_text(encoding="utf-8")

    def test_resolution_outcomes_are_append_only_scoped_and_event_bound(self) -> None:
        for required in (
            "CREATE TABLE engram.identity_resolution_outcomes",
            "hypothesis_id uuid NOT NULL",
            "resolution_event_id uuid NOT NULL",
            "actor_id uuid NOT NULL",
            "outcome text NOT NULL",
            "selected_entity_id uuid",
            "selected_probability double precision",
            "merge_id uuid",
            "reason text NOT NULL",
            "octet_length(reason) BETWEEN 1 AND 256",
            "UNIQUE (tenant_id, site_id, hypothesis_id)",
            "UNIQUE (tenant_id, site_id, resolution_event_id)",
            "outcome IN (",
            "ALTER TABLE engram.identity_resolution_outcomes ENABLE ROW LEVEL SECURITY",
            "ALTER TABLE engram.identity_resolution_outcomes FORCE ROW LEVEL SECURITY",
            "engram.context_matches(tenant_id, site_id, purpose_scope)",
            "EXECUTE FUNCTION engram.reject_immutable_mutation()",
            "REVOKE ALL ON engram.identity_resolution_outcomes FROM PUBLIC",
        ):
            self.assertIn(required, self.source)

    def test_human_and_automatic_merges_have_disjoint_durable_shapes(self) -> None:
        for required in (
            "ADD COLUMN decision_basis text NOT NULL DEFAULT 'AUTOMATIC'",
            "ADD COLUMN resolution_id uuid",
            "ALTER COLUMN merge_threshold DROP NOT NULL",
            "ALTER COLUMN automatic_merge_tolerance DROP NOT NULL",
            "decision_basis IN ('AUTOMATIC', 'HUMAN')",
            "decision_basis = 'AUTOMATIC'",
            "decision_basis = 'HUMAN'",
            "CREATE FUNCTION engram.require_identity_resolution_outcome()",
            "CREATE FUNCTION engram.require_entity_merge_members_v2()",
            "outcome_selected_probability IS DISTINCT FROM NEW.confidence",
            "candidate.candidate_entity_id = NEW.target_entity_id",
        ):
            self.assertIn(required, self.source)

    def test_projection_transitions_require_exact_resolution_history(self) -> None:
        for required in (
            "CREATE FUNCTION engram.guard_entity_projection_transition_v2()",
            "outcome.outcome = 'CONFIRM_NEW_ENTITY'",
            "outcome.outcome = 'MERGE_EXISTING_ENTITY'",
            "outcome.resolution_event_id = merge.source_event_id",
            "OLD.status = 'UNRESOLVED'",
            "NEW.status = 'ACTIVE'",
            "NEW.status = 'MERGED'",
            "NEW.merge_target_entity_id",
        ):
            self.assertIn(required, self.source)

    def test_workflow_keeps_one_deep_concrete_interface(self) -> None:
        for required in (
            "pub struct IdentityWorkflow",
            "pub async fn open_local_candidate",
            "pub async fn get_case",
            "pub async fn resolve",
            "pub async fn reverse_merge",
            "pub use engram_core::entity::HumanIdentityOutcome",
            "pub enum IdentityCaseState",
            "pub enum IdentityWorkflowError",
        ):
            self.assertIn(required, self.workflow)
        self.assertNotIn("pub trait Identity", self.workflow)

    def test_manifest_receipt_matches_the_additive_migration(self) -> None:
        digest = sha256(MIGRATION.read_bytes()).hexdigest()
        self.assertIn(
            f"{digest}  0017_identity_resolution_workflow.sql",
            MANIFEST.read_text(encoding="utf-8").splitlines(),
        )


if __name__ == "__main__":
    unittest.main()
