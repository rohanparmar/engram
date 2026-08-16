#!/usr/bin/env python3
"""Static contract checks for the local-development Pause admission seam."""

from __future__ import annotations

from pathlib import Path
import unittest


ROOT = Path(__file__).resolve().parents[1]
MIGRATION = ROOT / "db/migrations/0027_sync_control_admission.sql"


class SyncControlAdmissionContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.source = MIGRATION.read_text(encoding="utf-8")

    def test_function_is_a_narrow_owner_seam(self) -> None:
        for required in (
            "CREATE FUNCTION engram.admit_sync_pause(",
            "p_control_request_id uuid",
            "p_robot_id uuid",
            "p_robot_boot_id uuid",
            "p_reason text",
            "p_lifetime_milliseconds bigint",
            "RETURNS TABLE",
            "SECURITY DEFINER",
            "SET search_path = pg_catalog, engram, public",
            "GRANT EXECUTE ON FUNCTION engram.admit_sync_pause(",
            "TO engram_app",
            "REVOKE ALL ON FUNCTION engram.admit_sync_pause(",
            "FROM PUBLIC",
            "FROM engram_readonly",
        ):
            self.assertIn(required, self.source)

    def test_admission_is_scoped_and_append_only(self) -> None:
        for required in (
            "pg_advisory_xact_lock",
            "engram.current_tenant_id()",
            "engram.current_site_id()",
            "engram.current_actor_id()",
            "engram.current_purpose()",
            "authorization_profile",
            "engram.local-sync-control-capability/v1",
            "authorization_result",
            "AUTHORIZED",
            "PAUSE_EVIDENCE_UPLOAD",
            "date_trunc('milliseconds'",
            "uuidv7()",
            "gen_random_bytes(16)",
            "sync_control_audit_events",
            "sync_control_requests",
        ):
            self.assertIn(required, self.source)

    def test_structured_admission_results_cover_replay_conflict_and_hidden_target(self) -> None:
        for required in (
            "admission_result text",
            "status text",
            "outcome_id uuid",
            "CREATED",
            "EXACT_REPLAY",
            "IDEMPOTENCY_CONFLICT",
            "NOT_FOUND",
            "PENDING_EDGE_CONTACT",
            "WHEN unique_violation",
        ):
            self.assertIn(required, self.source)

    def test_owner_policies_are_narrow_and_direct_writes_remain_revoked(self) -> None:
        for required in (
            "TO engram_owner",
            "FOR SELECT",
            "FOR INSERT",
            "REVOKE INSERT ON engram.sync_control_audit_events FROM engram_app",
            "REVOKE INSERT ON engram.sync_control_requests FROM engram_app",
            "REVOKE EXECUTE ON FUNCTION engram.sync_control_request_hash(",
        ):
            self.assertIn(required, self.source)


if __name__ == "__main__":
    unittest.main()
